// Tries the page around the goose. A stand-in takes the place of wasm/goose.js and writes down what it is told.
import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { registerHooks } from 'node:module';
import { beforeEach, test } from 'node:test';
import { Window } from 'happy-dom';

const page = new Window({ url: 'http://localhost/' });
const { document } = page;
Object.assign(globalThis, { window: page, document, location: page.location, localStorage: page.localStorage, sessionStorage: page.sessionStorage });
Object.assign(globalThis, { innerWidth: 900, innerHeight: 600, devicePixelRatio: 1 });
for (const name of ['Document', 'Element', 'HTMLElement', 'SVGElement', 'MathMLElement', 'Node', 'ShadowRoot', 'ResizeObserver']) globalThis[name] = page[name];
for (const name of ['addEventListener', 'getComputedStyle', 'matchMedia']) globalThis[name] = page[name].bind(page);
globalThis.BroadcastChannel = class {
  postMessage() {}
};

// The clock and the frames only come when a test says so.
let tick;
let frame;
globalThis.setInterval = (fn) => void (tick = fn);
globalThis.requestAnimationFrame = (fn) => void (frame = fn);

const told = [];
let deeds = [];
let asked = [];
class Shell {
  constructor(_, opening) {
    told.push(['opening', JSON.parse(opening)]);
    return new Proxy(this, { get: (shell, name) => shell[name] ?? ((...args) => void told.push([name, ...args])) });
  }
  step() { return deeds.length ? JSON.stringify(deeds.splice(0)) : undefined; }
  draw() { return []; }
  reach() { return []; }
  cursor() { return ''; }
  sway() {}
  seat() {}
  robbed() { return false; }
}
globalThis.StandIn = Shell;
registerHooks({
  resolve: (name, context, next) =>
    name === './wasm/goose.js' ? { shortCircuit: true, url: 'data:text/javascript,export default async () => {}; export const Shell = StandIn;' } : next(name, context),
});

// The server lets in whoever says sesame.
globalThis.WebSocket = class {
  constructor() {
    queueMicrotask(() => this.onopen());
  }
  send(text) {
    if (this.open) return void asked.push(JSON.parse(text));
    this.open = text === 'sesame';
    queueMicrotask(() => (this.open ? this.onmessage({}) : this.onclose({ code: 4401 })));
  }
};

globalThis.fetch = async (url) => {
  return new Response(await readFile(String(url).startsWith('words/') ? new URL(`../src/${url}`, import.meta.url) : url));
};
const fonts = new page.EventTarget();
fonts.load = async () => [];
Object.defineProperty(document, 'fonts', { value: fonts });

const batch = JSON.stringify({ day: 1, like: '', ideas: { notes: [], memes: [] } });
localStorage.setItem('goose-settings', JSON.stringify({ language: 'en' }));
localStorage.setItem('goose-ideas', batch);
document.body.dataset.agent = '';
document.body.innerHTML = '<div id="backdrop"><div class="window"></div><div class="taskbar"></div></div><canvas id="sheet"></canvas><div id="reach"></div><div id="ui"></div>';

const later = () => new Promise((done) => setTimeout(done, 20));
const web = import('../src/web.js');
while (!document.getElementById('ui').shadowRoot?.firstChild?.onload) await later();
const { shadowRoot } = document.getElementById('ui');
shadowRoot.firstChild.onload();
await web;
const [[, opening]] = told;

const said = (...names) => told.filter(([name]) => names.includes(name));
function press(el, more = {}) {
  const e = new page.KeyboardEvent('keydown', { key: 'Escape', bubbles: true, composed: true, cancelable: true });
  Object.entries(more).forEach(([name, value]) => Object.defineProperty(e, name, { value }));
  if (more.taken) e.preventDefault();
  el.dispatchEvent(e);
}
const deed = async (...what) => {
  deeds.push(what);
  frame(0);
  await later();
};

beforeEach(() => {
  told.length = 0;
  asked = [];
});

test('she gets back the ideas of the day', () => {
  assert.equal(opening.memory['goose-ideas'], batch);
});

test('the menu marks the mode from the settings', async () => {
  await deed('menu', { x: 1, y: 1, name: 'Lady Honk', acts: ['quiet', 'normal', 'steroids'] });
  const menu = shadowRoot.querySelector('.menu');
  assert.equal(menu.querySelector('[aria-checked=true]').title, 'Normal');
  menu.querySelector('[title="On steroids"]').click();
  assert.deepEqual(said('menu'), [['menu', 'steroids']]);
});

test('Escape closes the bubble unless it was meant for something else', () => {
  press(document.body, { taken: true });
  press(document.body, { isComposing: true });
  press(document.body, { keyCode: 229 });
  assert.deepEqual(said('escape'), []);
  press(document.body);
  assert.equal(said('escape').length, 1);
});

test('Escape puts away an open menu and nothing else', async () => {
  await deed('menu', { x: 1, y: 1, name: 'Lady Honk', acts: [] });
  const menu = shadowRoot.querySelector('.menu');
  assert.equal(menu.hidden, false);
  press(document.body);
  assert.deepEqual([menu.hidden, said('escape').length], [true, 0]);
});

test('Escape in the settings leaves the bubble alone, but in the bubble it still closes it', () => {
  const settings = document.createElement('div');
  settings.className = 'window settings';
  document.getElementById('backdrop').append(settings);
  press(settings);
  press(document.body);
  assert.deepEqual(said('escape'), []);
  press(shadowRoot.querySelector('.panel'));
  assert.equal(said('escape').length, 1);
  settings.remove();
});

test('a deed that fails does not stop her', () => {
  deeds.push(['nobodyKnowsThis']);
  const before = frame;
  frame = null;
  assert.throws(() => before(0));
  assert.equal(frame, before);
});

test('what cannot be read without the password is asked for again once it is there', async () => {
  await deed('feeds', [{ id: 1 }]);
  await deed('agenda', 1, 2);
  assert.equal(said('locked').length, 2);
  assert.deepEqual(asked, []);
  await deed('password', 'sesame');
  assert.deepEqual(asked.map(({ wish }) => wish).sort(), ['agenda', 'news']);
});

test('what somebody wants instead of a step goes along with the no', async () => {
  await deed('password', 'sesame');
  await deed('task', 1, 'Tidy up', [], []);
  await deed('answer', '7', false, 'Dust off');
  assert.deepEqual(asked.at(-1), { id: '7', ok: false, instead: 'Dust off' });
});

test('the files of a task go to the brain', async () => {
  await deed('password', 'sesame');
  const files = [{ name: 'list.txt', kind: 'text/plain', data: 'bWlsaw==' }];
  await deed('task', 2, 'Read it', [], [], files);
  assert.deepEqual(asked.at(-1).files, files);
});

test('every page keeps the place somebody gave her, and the next one on duty hears of it', async () => {
  localStorage.setItem('goose-duty', JSON.stringify({ id: 'another', at: Date.now(), hidden: false }));
  tick();
  await deed('keep', 'goose-place', '{"x":20}');
  await deed('keep', 'goose-steps', '{"px":20}');
  assert.deepEqual([localStorage.getItem('goose-place'), localStorage.getItem('goose-steps')], ['{"x":20}', null]);
  localStorage.removeItem('goose-duty');
  tick();
  assert.deepEqual(said('recall').map(([, memory]) => JSON.parse(memory)['goose-place']), ['{"x":20}']);
});

test('only the page on duty looks at the clock and keeps what was said', async () => {
  tick();
  await deed('keep', 'goose-told', 'mine');
  assert.equal(localStorage.getItem('goose-told'), 'mine');
  const other = { id: 'other', at: Date.now(), hidden: false };
  localStorage.setItem('goose-duty', JSON.stringify(other));
  tick();
  await deed('keep', 'goose-told', 'too late');
  assert.equal(localStorage.getItem('goose-told'), 'mine');
  localStorage.setItem('goose-told', 'theirs');
  localStorage.removeItem('goose-duty');
  tick();
  assert.deepEqual(said('clock').map(([, duty]) => duty), [true, false, true]);
  assert.deepEqual(said('recall').map(([, memory]) => JSON.parse(memory)['goose-told']), ['theirs']);
});

test('a picture that did not arrive is reported as missed', async (t) => {
  const waits = [];
  t.mock.method(globalThis, 'setTimeout', (fn, ms) => void waits.push([fn, ms]));
  const { draw } = Shell.prototype;
  Shell.prototype.draw = () => ['props/nothing'];
  frame(0);
  Shell.prototype.draw = draw;
  while (!waits.length) await new Promise(setImmediate);
  const [[again, ms]] = waits;
  assert.deepEqual([said('missed'), ms], [[], 5000]);
  again();
  assert.deepEqual(said('missed'), [['missed', 'props/nothing']]);
});
