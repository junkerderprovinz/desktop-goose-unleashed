import { greet, knock, models, search, work } from './brain/index.js';
import { Problem } from './brain/problem.js';
import { agenda } from './calendar.js';
import { host, keep } from './host.js';
import { t } from './i18n.js';
import { nameOf, settings } from './store.js';

// The close code web/agent.mjs uses for a wrong password.
const LOCKED = 4401;

export class Locked extends Error {}

const base = (p) => String(p ?? '').split(/[\\/]/).pop();

// Puts what an agent does into words. Known tools have a sentence, the others bring a title
// or show everything they were given.
export function describe({ tool, input = {}, title, detail, path }) {
  if (!tool) return { label: title || t('tool.other', { tool: base(path) }), path, detail: detail ?? null };
  const at = input.file_path ?? input.path;
  const label = t(`tool.${tool}`, { file: base(at), url: String(input.url ?? '').replace(/^\w+:\/\//, '').split('/')[0] });
  if (label === undefined) return { label: t('tool.other', { tool }), path: at, detail: JSON.stringify(input, null, 1) };
  return { label, path: at, detail: input.command ?? (tool === 'Write' ? input.content : null) ?? input.new_string ?? input.pattern ?? input.query ?? input.url ?? null };
}

const brain = () => settings.brains.find((b) => b.id === settings.brain);
const task = (prompt) => ({ prompt, helper: settings.helper, name: nameOf(), brain: brain(), ask: settings.ask, folder: settings.folder, tools: settings.tools });

// A key typed into the settings is tried before it is kept.
const trying = (item) => (item.key ? { ...host, secret: async () => item.key } : host);

const here = {
  start: async (prompt, ui) => work(task(prompt), host, ui),
  greet: (item) => greet(item, settings.folder, trying(item)),
  knock: (item) => knock(item, settings.folder, trying(item)),
  agenda: (calendars, from, to) => agenda(calendars, from, to, host),
  models: async (item) => models({ ...item, key: item.key || (await host.secret(item.id)) }, host),
  search: (query) => search(query, host),
  keep,
};

// The brain sits behind web/agent.mjs. Every wish opens a socket of its own, with the password first.
function socket() {
  const own = new WebSocket(new URL('agent', location.href.replace(/^http/, 'ws')));
  return new Promise((resolve, reject) => {
    own.onopen = () => own.send(sessionStorage.getItem('goose-password') ?? '');
    own.onclose = (e) => reject(e.code === LOCKED ? new Locked() : new Problem('noServer'));
    own.onmessage = () => resolve(own);
  });
}

async function wish(what) {
  const own = await socket();
  return new Promise((resolve, reject) => {
    own.onclose = () => reject(new Problem('noServer'));
    own.onmessage = ({ data }) => {
      const { result, problem, params } = JSON.parse(data);
      if (problem) reject(new Problem(problem, params));
      else resolve(result);
    };
    own.send(JSON.stringify(what));
  });
}

const far = {
  async start(prompt, ui) {
    const own = await socket();
    let over = false;
    own.onclose = () => !over && ui.done({ problem: 'ended' });
    own.onmessage = async ({ data }) => {
      const { event, args } = JSON.parse(data);
      if (event === 'done') over = true;
      const ok = await ui[event](...args);
      if (event === 'confirm' && !over) own.send(JSON.stringify({ id: args[0], ok }));
    };
    own.send(JSON.stringify({ wish: 'work', ...task(prompt) }));
    return {
      stop() {
        over = true;
        own.close();
      },
    };
  },
  greet: (item) => wish({ wish: 'greet', brain: item, folder: settings.folder }),
  knock: (item) => wish({ wish: 'knock', tool: item, folder: settings.folder }),
  agenda: (calendars, from, to) => wish({ wish: 'agenda', calendars, from, to }),
  models: (item) => wish({ wish: 'models', brain: item }),
  search: (query) => wish({ wish: 'search', query }),
  keep: (id, value) => wish({ wish: 'keep', id, value }),
};

async function nobody() {
  throw new Problem('noServer');
}

// Plays three tasks the way a real agent reports them, questions included,
// so the browser preview shows the same flow without an agent behind it.
const demo = {
  demo: true,
  async start(prompt, ui) {
    let gone = false;
    let n = 0;
    const later = (ms) => new Promise((r) => setTimeout(r, ms));
    const use = async (tool, input, needsOk) => {
      const id = `demo-${++n}`;
      await later(600);
      if (gone) return false;
      ui.step(id, { tool, input });
      if (needsOk) await later(400);
      const ok = !needsOk || (!gone && (await ui.confirm(id, { tool, input })));
      await later(ok ? 900 : 200);
      if (!gone) ui.stepDone(id, { failed: !ok });
      return ok;
    };

    async function play(p) {
      if (/einkauf|shopping|liste|list to/.test(p)) {
        const ok = await use('Write', { file_path: 'goose-work/shopping-list.txt', content: 'milk\nbread\napples\ncoffee\n' }, true);
        return t(ok ? 'demoText.shoppingDone' : 'demoText.shoppingNo');
      }
      if (/räum|aufräum|tidy|clean/.test(p)) {
        await use('Glob', { pattern: '*' }, false);
        await later(700);
        if (!gone) ui.say(t('demoText.tidyLook'));
        const moved = await use('PowerShell', { command: 'New-Item -ItemType Directory archive; Move-Item screenshot-*.png archive' }, true);
        const deleted = await use('PowerShell', { command: 'Remove-Item empty.txt' }, true);
        return t('demoText.tidyDone', {
          moved: t(moved ? 'demoText.moved' : 'demoText.notMoved'),
          deleted: t(deleted ? 'demoText.deleted' : 'demoText.notDeleted'),
        });
      }
      if (/liegt|ordner|folder|what is in/.test(p)) {
        await use('Glob', { pattern: '*' }, false);
        return t('demoText.list');
      }
      return t('demoText.other');
    }

    play(prompt.toLowerCase()).then(async (text) => {
      await later(500);
      if (!gone) ui.done({ text });
    });
    return { stop: () => (gone = true) };
  },
  greet: nobody,
  knock: nobody,
  agenda: nobody,
  models: async () => [],
  search: nobody,
  keep: async () => {},
};

// The one door between the page and whoever does the thinking.
export const agent = window.__TAURI__ ? here : 'agent' in document.body.dataset ? far : demo;
