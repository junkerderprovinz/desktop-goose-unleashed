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

async function open(file) {
  const { mount } = await import(file);
  const el = page.document.createElement('section');
  page.document.body.append(el);
  const close = mount(el);
  await pause();
  [...el.querySelectorAll('button')].find((b) => b.textContent.trim() === 'Brain').click();
  await pause();
  const rows = () => [...el.querySelectorAll('[data-glim=ConnectionRow]')].map((row) => row.getAttribute('aria-label'));
  return { el, rows, close: () => (close(), el.remove()) };
}

test('she sees the windows of the desk until somebody switches that off', async () => {
  const { el, rows, close } = await open('../src/settings/settings.js');
  assert.deepEqual(rows(), ['Claude Code', 'KnightSight', 'KnightSight']);
  const toggle = el.querySelector('[role=switch][aria-label=KnightSight]');
  assert.equal(toggle.getAttribute('aria-checked'), 'true');
  toggle.click();
  assert.equal(JSON.parse(localStorage.getItem('goose-settings')).sight, false);
  close();
});

test('a server has no windows to offer but keeps what somebody added', async () => {
  page.document.body.dataset.agent = '';
  const { el, rows, close } = await open('../src/settings/settings.js?server');
  assert.deepEqual(rows(), ['Claude Code', 'KnightSight']);
  assert.equal(el.querySelector('[role=switch][aria-label=KnightSight]'), null);
  close();
});
