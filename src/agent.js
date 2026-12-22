import { t } from './i18n.js';
import { settings } from './store.js';

// The close code web/agent.mjs uses for a wrong password.
const LOCKED = 4401;

// One task, spoken in the stream-json protocol of the agent CLI. The bridge carries the
// lines: to a real process in the desktop app, to a scripted stand-in in the browser.
export class Session {
  constructor(bridge, ui) {
    this.bridge = bridge;
    this.ui = ui;
    this.finished = false;
  }

  async start(prompt) {
    await this.bridge.start({ line: (l) => this.onLine(l), exit: () => this.onExit() });
    this.bridge.send({ type: 'control_request', request_id: 'init', request: { subtype: 'initialize' } });
    this.bridge.send({ type: 'user', message: { role: 'user', content: prompt } });
  }

  onLine(line) {
    let m;
    try {
      m = JSON.parse(line);
    } catch {
      return;
    }
    if (m.type === 'assistant') {
      for (const c of m.message?.content ?? []) {
        if (c.type === 'tool_use') this.ui.step(c.id, describe(c.name, c.input));
        if (c.type === 'text' && c.text.trim()) this.ui.say(c.text.trim());
      }
    } else if (m.type === 'user' && Array.isArray(m.message?.content)) {
      for (const c of m.message.content) if (c.type === 'tool_result') this.ui.stepDone(c.tool_use_id, c.is_error);
    } else if (m.type === 'control_request' && m.request?.subtype === 'can_use_tool') {
      this.ask(m);
    } else if (m.type === 'result') {
      this.finished = true;
      this.ui.done(m.result ?? '', m.is_error);
      this.bridge.close();
    }
  }

  async ask(m) {
    const { tool_name: tool, input, tool_use_id: id } = m.request;
    const ok = await this.ui.confirm(tool, input, describe(tool, input), id);
    const response = ok
      ? { behavior: 'allow', updatedInput: input }
      : { behavior: 'deny', message: 'The user declined this action. Do not try it another way.' };
    this.bridge.send({ type: 'control_response', response: { subtype: 'success', request_id: m.request_id, response } });
  }

  onExit() {
    if (!this.finished) this.ui.done(t('ended'), true);
    this.finished = true;
  }

  stop() {
    this.finished = true;
    this.bridge.stop();
  }
}

const base = (p) => String(p ?? '').split(/[\\/]/).pop();

export function describe(tool, input = {}) {
  const label = t(`tool.${tool}`) === undefined ? t('tool.other', { tool }) : t(`tool.${tool}`, {
    file: base(input.file_path ?? input.path),
    url: String(input.url ?? '').replace(/^\w+:\/\//, '').split('/')[0],
  });
  const detail = input.command ?? (tool === 'Write' ? input.content : null) ?? input.pattern ?? input.query ?? null;
  return { label, detail };
}

export function tauriBridge() {
  const { invoke } = window.__TAURI__.core;
  const { listen } = window.__TAURI__.event;
  let run = 0;
  let handlers = null;
  listen('agent-line', (e) => e.payload.run === run && handlers?.line(e.payload.line));
  listen('agent-exit', (e) => e.payload.run === run && handlers?.exit());
  listen('agent-stderr', (e) => e.payload.run === run && console.warn(e.payload.line));
  return {
    demo: false,
    async start(h) {
      handlers = h;
      ({ run } = await invoke('agent_start', { command: settings.brains.find((b) => b.id === settings.brain).command }));
    },
    send: (o) => invoke('agent_send', { line: JSON.stringify(o) }),
    close: () => invoke('agent_close'),
    stop: () => invoke('agent_stop'),
  };
}

export class Locked extends Error {}

// Talks to the agent that web/serve.mjs starts. One socket is one task, and it opens with the password.
export function socketBridge(password) {
  let socket = null;
  return {
    demo: false,
    start(h) {
      const own = new WebSocket(new URL('agent', location.href.replace(/^http/, 'ws')));
      socket = own;
      return new Promise((resolve, reject) => {
        own.onopen = () => own.send(password());
        own.onclose = (e) => reject(e.code === LOCKED ? new Locked() : new Error(own.url));
        own.onmessage = () => {
          own.onmessage = (e) => own === socket && h.line(e.data);
          own.onclose = () => own === socket && h.exit();
          resolve();
        };
      });
    },
    send: (o) => socket.send(JSON.stringify(o)),
    close: () => socket.close(1000),
    stop: () => socket.close(),
  };
}

// Plays three tasks the way the real CLI reports them, permission requests included,
// so the browser preview shows the same flow without an agent behind it.
export function demoBridge() {
  let h = null;
  let answer = null;
  let gone = false;
  let n = 0;
  const later = (ms) => new Promise((r) => setTimeout(r, ms));
  const emit = (o) => !gone && h.line(JSON.stringify(o));

  const say = async (text) => {
    await later(700);
    emit({ type: 'assistant', message: { content: [{ type: 'text', text }] } });
  };
  const use = async (name, input, needsOk) => {
    const id = `demo-${++n}`;
    await later(600);
    emit({ type: 'assistant', message: { content: [{ type: 'tool_use', id, name, input }] } });
    let ok = true;
    if (needsOk) {
      await later(400);
      emit({ type: 'control_request', request_id: id, request: { subtype: 'can_use_tool', tool_name: name, input, tool_use_id: id } });
      ok = await new Promise((r) => (answer = r));
    }
    await later(ok ? 900 : 200);
    emit({ type: 'user', message: { content: [{ type: 'tool_result', tool_use_id: id, is_error: !ok }] } });
    return ok;
  };
  const finish = async (text) => {
    await later(500);
    emit({ type: 'result', subtype: 'success', is_error: false, result: text });
  };

  async function play(prompt) {
    const p = prompt.toLowerCase();
    if (/einkauf|shopping|liste|list to/.test(p)) {
      const ok = await use('Write', { file_path: 'goose-work/shopping-list.txt', content: 'milk\nbread\napples\ncoffee\n' }, true);
      return finish(t(ok ? 'demoText.shoppingDone' : 'demoText.shoppingNo'));
    }
    if (/räum|aufräum|tidy|clean/.test(p)) {
      await use('Glob', { pattern: '*' }, false);
      await say(t('demoText.tidyLook'));
      const moved = await use('PowerShell', { command: 'New-Item -ItemType Directory archive; Move-Item screenshot-*.png archive' }, true);
      const deleted = await use('PowerShell', { command: 'Remove-Item empty.txt' }, true);
      return finish(t('demoText.tidyDone', {
        moved: t(moved ? 'demoText.moved' : 'demoText.notMoved'),
        deleted: t(deleted ? 'demoText.deleted' : 'demoText.notDeleted'),
      }));
    }
    if (/liegt|ordner|folder|what is in/.test(p)) {
      await use('Glob', { pattern: '*' }, false);
      return finish(t('demoText.list'));
    }
    return finish(t('demoText.other'));
  }

  return {
    demo: true,
    async start(handlers) {
      h = handlers;
      gone = false;
    },
    send(o) {
      if (o.type === 'control_request') emit({ type: 'control_response', response: { subtype: 'success', request_id: o.request_id } });
      if (o.type === 'user') play(o.message.content);
      if (o.type === 'control_response') answer?.(o.response.response.behavior === 'allow');
    },
    close() {},
    stop() {
      gone = true;
    },
  };
}
