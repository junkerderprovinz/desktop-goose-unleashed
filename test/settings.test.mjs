import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { Window } from 'happy-dom';

const page = new Window({ url: 'http://localhost/' });
Object.assign(globalThis, { window: page, document: page.document, localStorage: page.localStorage });
for (const name of ['CustomEvent', 'Element', 'Event', 'HTMLElement', 'MathMLElement', 'MutationObserver', 'Node', 'ResizeObserver', 'ShadowRoot', 'SVGElement']) {
  globalThis[name] = page[name];
}
for (const name of ['getComputedStyle', 'matchMedia', 'requestAnimationFrame', 'cancelAnimationFrame']) globalThis[name] = page[name].bind(page);
// A real one would keep the test running.
globalThis.BroadcastChannel = class {
  postMessage() {}
};
globalThis.fetch = async (url) => new Response(await readFile(url));
const old = { id: 1, client: 'knightsight', command: 'node "knightsight-mcp.mjs"' };
localStorage.setItem('goose-settings', JSON.stringify({ language: 'en', helper: 'goose', tools: [old] }));

const pause = () => new Promise((done) => setTimeout(done, 100));
const saved = () => JSON.parse(localStorage.getItem('goose-settings'));

async function open(file, tab = 'Brain') {
  const { mount } = await import(file);
  const el = page.document.createElement('section');
  page.document.body.append(el);
  const close = mount(el);
  await pause();
  [...el.querySelectorAll('button')].find((b) => b.textContent.trim() === tab).click();
  await pause();
  const rows = () => [...el.querySelectorAll('[data-glim=ConnectionRow]')].map((row) => row.getAttribute('aria-label'));
  const row = (label) => [...el.querySelectorAll('[data-glim=FieldRow]')].find((r) => r.textContent.includes(label));
  return { el, row, rows, close: () => (close(), el.remove()) };
}

test('she sees the windows of the desk until somebody switches that off', async () => {
  const { el, rows, close } = await open('../src/settings/settings.js');
  assert.deepEqual(rows(), ['Claude Code', 'KnightSight', 'KnightSight']);
  const toggle = el.querySelector('[role=switch][aria-label=KnightSight]');
  assert.equal(toggle.getAttribute('aria-checked'), 'true');
  toggle.click();
  assert.equal(saved().sight, false);
  close();
});

test('a server has no windows to offer but keeps what somebody added', async () => {
  page.document.body.dataset.agent = '';
  const { el, rows, close } = await open('../src/settings/settings.js?server');
  assert.deepEqual(rows(), ['Claude Code', 'KnightSight']);
  assert.equal(el.querySelector('[role=switch][aria-label=KnightSight]'), null);
  close();
});

test('a time that is only half typed changes nothing', async () => {
  for (const tab of ['Noise', 'Calendar']) {
    localStorage.setItem('goose-settings', JSON.stringify({ ...saved(), digest: true, home: true }));
    const { el, close } = await open('../src/settings/settings.js?times', tab);
    const parts = [...el.querySelectorAll('[role=spinbutton]')];
    assert.ok(parts.length > 1, tab);
    for (const part of parts) {
      part.focus();
      part.dispatchEvent(new page.KeyboardEvent('keydown', { key: 'Backspace', bubbles: true, cancelable: true }));
    }
    await pause();
    const { nightHours = [''], digestAt = '', homeAt = '' } = saved();
    assert.ok(![nightHours, ...(nightHours ?? []), digestAt, homeAt].includes(null), tab);
    close();
  }
});

// Offers the files the way a browser does, where a chosen file fires no second event until the field is cleared.
function choose(input, files) {
  let value = 'chosen';
  Object.defineProperty(input, 'files', { configurable: true, get: () => (value ? files : []) });
  Object.defineProperty(input, 'value', { configurable: true, get: () => value, set: (next) => (value = next) });
  input.dispatchEvent(new page.Event('change', { bubbles: true }));
  return () => value;
}

test('the same honk can be chosen again', async () => {
  globalThis.FileReader = page.FileReader;
  const { el, close } = await open('../src/settings/settings.js?honk', 'Noise');
  const left = choose(el.querySelector('input[type=file]'), [new page.File(['b2dn'], 'honk.mp3', { type: 'audio/mpeg' })]);
  await pause();
  assert.equal(left(), '');
  assert.equal(JSON.parse(localStorage.getItem('goose-honks')).length, 1);
  close();
});

test('a picture nobody can open is refused and the others are kept', async () => {
  const shelf = [];
  globalThis.indexedDB = {
    open() {
      const request = {};
      queueMicrotask(() => {
        const store = { objectStore: () => ({ add: (f) => shelf.push(f.name), getAll: () => ({ result: [...shelf] }) }) };
        request.result = { transaction: () => (queueMicrotask(() => store.oncomplete()), store), close() {} };
        request.onsuccess();
      });
      return request;
    },
  };
  globalThis.Image = class {
    decode = async () => {
      if (this.src.includes('broken')) throw new Error('no picture');
    };
  };
  const { createObjectURL, revokeObjectURL } = URL;
  Object.assign(URL, { createObjectURL: (file) => file.name, revokeObjectURL() {} });
  const { el, row, close } = await open('../src/settings/settings.js?meme', 'Nonsense');
  const left = choose(el.querySelector('input[type=file]'), [{ name: 'duck.png' }, { name: 'broken.heic' }]);
  await pause();
  assert.deepEqual(shelf, ['duck.png']);
  assert.equal(left(), '');
  assert.match(row('Memes for the goose').textContent, /Throw out 1.*won.t open/);
  Object.assign(URL, { createObjectURL, revokeObjectURL });
  close();
});

test('only somebody with a brain is offered fresh ideas', async () => {
  localStorage.setItem('goose-settings', JSON.stringify({ ...saved(), brains: [{ id: 1, client: 'claude-code', command: 'claude' }] }));
  const thinks = await open('../src/settings/settings.js?ideas', 'Nonsense');
  thinks.row('Fresh ideas').querySelector('[role=switch]').click();
  assert.equal(saved().ideas, true);
  thinks.close();
  localStorage.setItem('goose-settings', JSON.stringify({ ...saved(), brains: [] }));
  const alone = await open('../src/settings/settings.js?no-ideas', 'Nonsense');
  assert.equal(alone.row('Fresh ideas'), undefined);
  alone.close();
});

test('a desktop only offers what it can do, and says what it misses on Wayland', async () => {
  delete page.document.body.dataset.agent;
  const about = { able: false, auto: false, stand: { kind: 'unchecked' }, can: { windows: false, fullScreen: false, screen: false }, wayland: false };
  page.__TAURI__ = {
    core: { invoke: async (name) => ({ update_stand: about, troubles: [] })[name] ?? null },
    event: { listen: async () => () => {} },
  };
  const mischief = await open('../src/settings/settings.js?mac', 'Nonsense');
  assert.equal(mischief.row('Push windows around'), undefined);
  assert.equal(mischief.row('Push the screen crooked'), undefined);
  assert.ok(mischief.row('Bring the family'));
  mischief.close();
  const general = await open('../src/settings/settings.js?mac', 'General');
  assert.equal(general.row('Hide in full screen'), undefined);
  general.close();

  Object.assign(about, { can: { windows: true, fullScreen: true, screen: false }, wayland: true });
  const wayland = await open('../src/settings/settings.js?wayland', 'General');
  assert.match(wayland.row('Hide in full screen').innerHTML, /Wayland/);
  wayland.close();
});
