import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { Window } from 'happy-dom';

const page = new Window({ url: 'http://tauri.localhost/window.html#panel' });
const { document } = page;
Object.assign(globalThis, { window: page, document, location: page.location, localStorage: page.localStorage, screen: page.screen });
for (const name of ['Document', 'Element', 'HTMLElement', 'SVGElement', 'MathMLElement', 'Node', 'ShadowRoot', 'ResizeObserver']) globalThis[name] = page[name];
globalThis.addEventListener = page.addEventListener.bind(page);
globalThis.BroadcastChannel = class {};
globalThis.fetch = async (url) => new Response(await readFile(url));
Object.assign(globalThis, { outerWidth: 440, innerWidth: 440 });
const asked = [];
page.__TAURI__ = { core: { invoke: async (name) => void asked.push(name) }, event: { listen: async () => {} } };
document.body.innerHTML = '<section hidden></section>';
await import('../src/window.js');

test('the bubble has the room of the screen, however far the page is zoomed', () => {
  const room = () => ['--room-x', '--room-y'].map((name) => document.documentElement.style.getPropertyValue(name));
  assert.deepEqual(room(), ['1024px', '768px']);
  globalThis.innerWidth = 352;
  page.dispatchEvent(new page.Event('resize'));
  assert.deepEqual(room(), ['819.2px', '614.4px']);
});

test('a web view that does not know its window counts as not zoomed', () => {
  Object.assign(globalThis, { outerWidth: 0, innerWidth: 440 });
  page.dispatchEvent(new page.Event('resize'));
  assert.equal(document.documentElement.style.getPropertyValue('--room-x'), '1024px');
});

test('Escape that only drops a word of Japanese leaves the window open', () => {
  const press = (more) => document.body.dispatchEvent(Object.defineProperties(new page.KeyboardEvent('keydown', { key: 'Escape', bubbles: true }), more));
  press({ isComposing: { value: true } });
  press({ keyCode: { value: 229 } });
  assert.ok(!asked.includes('escape'));
  press({});
  assert.ok(asked.includes('escape'));
});
