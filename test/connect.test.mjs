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
const about = { able: false, auto: false, stand: { kind: 'unchecked' }, can: { windows: true, fullScreen: true, screen: true }, wayland: false };
page.__TAURI__ = {
  core: {
    async invoke(name, what) {
      if (name === 'troubles') return reported;
      if (name === 'update_stand') return about;
      asked.push(what);
      return answers[what.wish](what);
    },
  },
  event: {
    async listen(name, ear) {
      ears[name] = ear;
      return () => {};
    },
  },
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

test('a connection is added once however often the button is pressed', async () => {
  let kept;
  answers.keep = () => new Promise((done) => (kept = () => done({ result: null })));
  const { press, type, field, close } = await open({ brains: [claude], brain: 1 });
  await press('Connect');
  await press('Open WebUI');
  await type('Key', 'sesame');
  await press('Connect', -1);
  await press('Connect', -1);
  assert.equal(wishes('keep').length, 1);
  kept();
  await pause();
  assert.equal(saved().brains.length, 2);
  assert.equal(field('Key'), null);
  answers.keep = () => ({ result: null });
  close();
});

test('another kind in place of an edited one needs a key of its own', async () => {
  const { buttons, press, type, field, close } = await open({ brains: [openai], brain: 2 });
  await press('Edit');
  assert.equal(field('Key').placeholder, 'Already locked away');
  await press('Back');
  await press('Mistral');
  await type('Model', 'large');
  assert.equal(field('Key').placeholder, '');
  assert.equal(buttons('Save')[0].disabled, true);
  await type('Key', 'sesame');
  await press('Save');
  const [mistral, ...more] = saved().brains;
  assert.deepEqual([mistral.client, more.length, saved().brain], ['mistral', 0, mistral.id]);
  assert.deepEqual(wishes('keep').map(({ id, value }) => [id, value]), [[mistral.id, 'sesame'], [2, '']]);
  close();
});

test('back and the same kind again goes on with the edit', async () => {
  const { buttons, press, field, close } = await open({ brains: [openai], brain: 2 });
  await press('Edit');
  await press('Back');
  await press('OpenAI');
  assert.deepEqual([field('Key').placeholder, field('Model').value, buttons('Save')[0].disabled], ['Already locked away', 'gpt', false]);
  await press('Save');
  assert.deepEqual(saved().brains, [{ ...openai, name: '' }]);
  close();
});

test('the field for the model tells why it has no list', async () => {
  answers.models = ({ brain }) => (brain.key ? { problem: 'badKey', params: {} } : { problem: 'noAnswer', params: { address: 'nowhere' } });
  const { press, type, close } = await open({ brains: [claude], brain: 1 });
  const said = () => page.document.querySelector('[data-glim=PickerWindow]').textContent;
  await press('Connect');
  await press('Open WebUI');
  await pause(600);
  assert.doesNotMatch(said(), /Nobody answers/);
  await type('Key', 'wrong');
  await pause(600);
  assert.match(said(), /Open WebUI does not like that key\./);
  answers.models = () => ({ result: [] });
  close();
});

test('the result of a test goes away with an edit', async () => {
  answers.greet = () => ({ problem: 'badKey', params: {} });
  const { press, type, row, close } = await open({ brains: [openai], brain: 2 });
  await press('Test');
  assert.match(row('OpenAI').textContent, /Not connected/);
  await press('Edit');
  await type('Key', 'right');
  await press('Save');
  assert.match(row('OpenAI').textContent, /Not checked/);
  answers.greet = () => ({ result: 'Somebody' });
  close();
});

test('a row shows what the program could not read until a test says otherwise', async () => {
  reported = [{ id: 2, problem: 'badKey', params: {} }];
  const { press, row, close } = await open({ brains: [claude, openai], brain: 1 });
  assert.match(row('OpenAI').textContent, /Not connected/);
  assert.match(row('Claude Code').textContent, /Not checked/);
  await press('Test', 1);
  assert.match(row('OpenAI').textContent, /Connected/);
  ears.troubles({ payload: [{ id: 2, problem: 'noAnswer', params: { address: 'nowhere' } }] });
  await pause();
  assert.match(row('OpenAI').textContent, /Not connected/);
  ears.troubles({ payload: [] });
  await pause();
  assert.match(row('OpenAI').textContent, /Not checked/);
  reported = [];
  close();
});

test('another kind in place of a brain that rests lets the other one go on thinking', async () => {
  const { press, close } = await open({ brains: [claude, openai], brain: 1 });
  await press('Edit', 1);
  await press('Back');
  await press('Ollama');
  await press('Save');
  assert.deepEqual([saved().brains.map((b) => b.client), saved().brain], [['claude-code', 'ollama'], 1]);
  close();
});

test('only an address that is typed to its end gets to see the key', async () => {
  const server = { id: 3, client: 'openwebui', address: 'https://api.example.com', key: '', model: '', sealed: ['key'] };
  const { press, type, field, close } = await open({ brains: [server], brain: 3 });
  await press('Edit');
  await pause(600);
  asked = [];
  await type('Address', 'https://api.example.co');
  await pause(600);
  assert.deepEqual(wishes('models'), []);
  field('Address').dispatchEvent(new page.Event('change', { bubbles: true }));
  await pause(600);
  assert.deepEqual(wishes('models').map(({ brain }) => brain.address), ['https://api.example.co']);
  close();
});

test('a key nobody has to give can be taken away again', async () => {
  const server = { id: 3, client: 'openwebui', address: 'http://nas:3000/api', model: '', sealed: ['key'] };
  const { buttons, press, field, close } = await open({ brains: [server], brain: 3 });
  const inWindow = () => buttons('Remove').filter((b) => b.closest('[data-glim=PickerWindow]'));
  await press('Edit');
  inWindow()[0].click();
  await pause();
  assert.deepEqual([field('Key').placeholder, inWindow().length], ['', 0]);
  await press('Save');
  assert.equal(saved().brains[0].sealed, undefined);
  assert.deepEqual(wishes('keep').map(({ id, value }) => [id, value]), [[3, '']]);
  close();
});

test('a key the connection needs can only be replaced', async () => {
  const { buttons, press, close } = await open({ brains: [openai], brain: 2 });
  await press('Edit');
  assert.ok(!buttons('Remove').some((b) => b.closest('[data-glim=PickerWindow]')));
  close();
});

test('a service that paints is picked once, keeps its key in the safe and can go again', async () => {
  answers.painters = () => ({ result: ['flux'] });
  const { buttons, press, type, row, close } = await open({ brains: [claude], brain: 1 });
  assert.equal(saved().painter, undefined);
  const add = buttons('Connect').length;
  await press('Connect', 1);
  assert.equal(buttons('Mistral').length, 0);
  await press('OpenAI');
  await type('Key', 'sesame');
  await pause(600);
  assert.deepEqual([wishes('painters').at(-1).painter.key, wishes('models').length], ['sesame', 0]);
  await press('Back');
  await press('LocalAI');
  await type('Key', 'sesame');
  await press('Connect', -1);
  const { painter } = saved();
  assert.deepEqual([painter.client, painter.key, painter.sealed], ['localai', undefined, ['key']]);
  assert.deepEqual(wishes('keep').map(({ id, value }) => [id, value]), [[painter.id, 'sesame']]);
  assert.equal(buttons('Connect').length, add - 1);

  await press('Test', -1);
  assert.match(row('LocalAI').textContent, /Connected/);
  await press('Remove', -1);
  await press('Really remove?', -1);
  assert.equal(saved().painter, null);
  assert.deepEqual(wishes('keep').at(-1), { wish: 'keep', id: painter.id, value: '' });
  close();
});
