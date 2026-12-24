import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { Window } from 'happy-dom';

const page = new Window();
Object.assign(globalThis, { window: page, document: page.document, localStorage: page.localStorage, FormData: page.FormData });
for (const name of ['Element', 'HTMLElement', 'SVGElement', 'MathMLElement', 'Node', 'ShadowRoot']) globalThis[name] = page[name];
// A real one would keep the test running.
globalThis.BroadcastChannel = class {};
globalThis.fetch = async (url) => new Response(await readFile(url));
localStorage.setItem('goose-settings', JSON.stringify({ language: 'en' }));
const { mountMenu, mountPanel, mountPicker } = await import('../src/ui/ui.js');

async function open(mount, props) {
  const el = page.document.createElement('section');
  page.document.body.append(el);
  const acts = [];
  const view = mount(el, (act) => acts.push(act));
  await view.show(props);
  const press = (text) => [...el.querySelectorAll('button')].find((b) => b.textContent === text).click();
  return { el, acts, press, show: view.show, find: (selector) => el.querySelector(selector) };
}
const panel = (view) => open(mountPanel, { view });

const ask = { phase: 'ask', name: 'Lady Honk', examples: ['Tidy up', 'Write a list'], toys: ['ball', 'cage'], demo: false };
const work = { phase: 'work', prompt: 'Tidy up', log: [], confirm: null };
const step = (more) => ({ kind: 'step', label: 'Reading a.txt', status: 'ok', ...more });
const HOSTILE = '<img src=x onerror=alert(1)>';

test('the panel asks who she is and what to do, with the field ready to type', async () => {
  const { el, find } = await panel(ask);
  assert.equal(find('.title').textContent, 'Lady HonkWhat can I do for you?');
  assert.equal(page.document.activeElement, find('textarea'));
  assert.equal(find('.demo'), null);
  assert.equal(el.hidden, false);
});

test('Enter sends and Shift with Enter starts a new line', async () => {
  const { acts, find } = await panel(ask);
  const enter = (shiftKey) => find('textarea').dispatchEvent(new page.KeyboardEvent('keydown', { key: 'Enter', shiftKey, bubbles: true, cancelable: true }));
  find('textarea').value = ' clean the pond ';
  enter(true);
  assert.deepEqual(acts, []);
  enter(false);
  assert.deepEqual(acts, [{ act: 'send', text: 'clean the pond' }]);
});

test('an empty wish is not sent', async () => {
  const { acts, find, press } = await panel(ask);
  find('textarea').value = '  \n';
  press('Go');
  assert.deepEqual(acts, []);
});

test('examples and toys say which one was pressed', async () => {
  const { acts, press } = await panel(ask);
  press('Write a list');
  press('Cage');
  press('×');
  assert.deepEqual(acts, [{ act: 'example', i: 1 }, { act: 'toy', id: 'cage' }, { act: 'close' }]);
});

test('the password goes out as typed and a wrong one is named', async () => {
  const { acts, find, press, show } = await panel({ phase: 'lock', wrongPassword: false });
  assert.equal(page.document.activeElement, find('input'));
  assert.equal(find('.err'), null);
  find('input').value = ' secret ';
  press('Go');
  assert.deepEqual(acts, [{ act: 'password', text: ' secret ' }]);
  await show({ view: { phase: 'lock', wrongPassword: true } });
  assert.match(find('.err').textContent, /Wrong/);
});

test('the log tells how each step went', async () => {
  const log = [step(), step({ status: 'skip' }), step({ unasked: true }), step({ status: 'run' }), { kind: 'say', text: 'Found it.' }];
  const { acts, el, find, press } = await panel({ ...work, log });
  const lines = [...el.querySelectorAll('.steps li')].map((li) => li.textContent.replace(/\s+/g, ' ').trim());
  assert.deepEqual(lines, ['✓Reading a.txt', '○Reading a.txt skipped', '✓Reading a.txt without asking', 'Reading a.txt']);
  assert.ok(find('.run .spin'));
  assert.equal(find('.log .said').textContent, 'Found it.');
  assert.equal(find('.state.work').textContent, 'On it');
  press('Stop');
  assert.deepEqual(acts, [{ act: 'stop' }]);
});

test('a question waits for one of three answers', async () => {
  const { acts, find, press } = await panel({ ...work, confirm: { label: 'Writing a.txt', path: '/tmp/a.txt', detail: 'milk' } });
  assert.equal(find('.state.wait').textContent, 'Waiting for you');
  assert.equal(find('.path').textContent, '/tmp/a.txt');
  assert.equal(find('pre').textContent, 'milk');
  ['Yes, go ahead', 'Better not', 'Yes to all'].forEach(press);
  assert.deepEqual(acts, [{ act: 'allow' }, { act: 'deny' }, { act: 'trust' }]);
});

test('the end shows the result and offers a new task', async () => {
  const { acts, find, press, show } = await panel({ ...work, phase: 'done', result: 'All done', failed: false });
  assert.equal(find('.said').className, 'said');
  press('New task');
  press('Close');
  assert.deepEqual(acts, [{ act: 'new' }, { act: 'close' }]);
  await show({ view: { ...work, phase: 'done', result: 'No brain', failed: true } });
  assert.equal(find('.said.err').textContent, 'No brain');
  assert.equal(find('.state.done').textContent, "That didn't work");
});

test('nothing an agent writes becomes part of the page', async () => {
  const log = [step({ label: HOSTILE }), { kind: 'say', text: HOSTILE }];
  const confirm = { label: HOSTILE, path: HOSTILE, detail: HOSTILE };
  const { el, show } = await panel({ ...work, prompt: HOSTILE, log, confirm });
  assert.equal(el.querySelector('img'), null);
  assert.equal(el.textContent.split(HOSTILE).length, 7);
  await show({ view: { ...work, phase: 'done', result: HOSTILE } });
  assert.equal(el.querySelector('img'), null);
});

test('the outline of the bubble comes from outside and null puts the panel away', async () => {
  const { el, find, show } = await panel(ask);
  await show({ view: ask, outline: 'M0 0L9 9Z' });
  assert.equal(find('svg path').getAttribute('d'), 'M0 0L9 9Z');
  await show(null);
  assert.equal(el.hidden, true);
  assert.equal(find('.talk'), null);
});

test('the picker offers both helpers by name', async () => {
  const { acts, press } = await open(mountPicker, { view: { names: { goose: 'Berta', booh: 'Sir Booh' } } });
  press('Berta');
  press('Sir Booh');
  assert.deepEqual(acts, [{ act: 'pick', helper: 'goose' }, { act: 'pick', helper: 'booh' }]);
});

test('the menu lists the errands of the moment', async () => {
  const { acts, el, press, show } = await open(mountMenu, { view: { name: 'Lady Honk', errands: ['meme', 'tidy'], sound: true, desktop: false } });
  const labels = () => [...el.querySelectorAll('button')].map((b) => b.textContent);
  assert.deepEqual(labels(), ['Bring me a meme', 'Tidy up', 'Sound off', 'Settings']);
  press('Tidy up');
  press('Sound off');
  assert.deepEqual(acts, [{ act: 'tidy' }, { act: 'sound' }]);
  await show({ view: { name: 'Lady Honk', errands: [], sound: false, desktop: true } });
  assert.deepEqual(labels(), ['Sound on', 'Settings', 'Quit']);
});
