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

const pause = (ms = 50) => new Promise((done) => setTimeout(done, ms));

// The program behind the window: what it answers, what it was asked, and how it tells news.
const answers = { keep: () => ({ result: null }), models: () => ({ result: [] }), greet: () => ({ result: 'Somebody' }) };
const ears = {};
let asked = [];
let reported = [];
page.__TAURI__ = {
  core: {
    async invoke(name, what) {
      if (name === 'troubles') return reported;
      asked.push(what);
      return answers[what.wish](what);
    },
  },
  event: { listen: async (name, ear) => (ears[name] = ear) },
};

const claude = { id: 1, client: 'claude-code', command: 'claude' };
const openai = { id: 2, client: 'openai', model: 'gpt', sealed: ['key'] };
const saved = () => JSON.parse(localStorage.getItem('goose-settings'));
const wishes = (wish) => asked.filter((what) => what.wish === wish);

let windows = 0;
async function open(settings) {
  asked = [];
  localStorage.setItem('goose-settings', JSON.stringify({ language: 'en', helper: 'goose', sight: false, ...settings }));
  const { mount } = await import(`../src/settings/settings.js?connect${windows++}`);
  const el = page.document.createElement('section');
  page.document.body.append(el);
  const close = mount(el);
  await pause();
  const buttons = (text) => [...page.document.querySelectorAll('button')].filter((b) => b.textContent.trim() === text);
  const press = async (text, at = 0) => {
    buttons(text).at(at).click();
    await pause();
  };
  const field = (label) => page.document.querySelector(`[data-glim=PickerWindow] input[aria-label="${label}"]`);
  const type = async (label, text) => {
    field(label).value = text;
    field(label).dispatchEvent(new page.Event('input', { bubbles: true }));
    await pause();
  };
  const row = (name) => el.querySelector(`[data-glim=ConnectionRow][aria-label="${name}"]`);
  await press('Brain');
  return { buttons, press, field, type, row, close: () => (close(), el.remove()) };
}

test('a brain that was just connected does the thinking', async () => {
  const { press, close } = await open({ brains: [claude], brain: 1 });
  await press('Connect');
  await press('Ollama');
  await press('Connect', -1);
  const { brains, brain } = saved();
  assert.deepEqual(brains.map((b) => b.client), ['claude-code', 'ollama']);
  assert.equal(brain, brains[1].id);
  close();
});

test('an edit leaves the thinking to whoever did it before', async () => {
  const { press, type, close } = await open({ brains: [claude, openai], brain: 1 });
  await press('Edit', 1);
  await type('Name', 'Mine');
  await press('Save');
  assert.equal(saved().brains[1].name, 'Mine');
  assert.equal(saved().brain, 1);
  close();
});
