import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { Window } from 'happy-dom';
import { nextTick } from 'vue';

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

const ask = { phase: 'ask', name: 'Lady Honk', examples: ['Tidy up', 'Write a list'], demo: false };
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

test('Enter that only ends a word of Japanese does not send yet', async () => {
  const { acts, find } = await panel(ask);
  const enter = (more) => {
    const e = new page.KeyboardEvent('keydown', { key: 'Enter', bubbles: true, cancelable: true });
    Object.entries(more).forEach(([name, value]) => Object.defineProperty(e, name, { value }));
    find('textarea').dispatchEvent(e);
  };
  find('textarea').value = '池';
  enter({ isComposing: true });
  // WebKit has ended the word by the time it reports the key.
  enter({ keyCode: 229 });
  assert.deepEqual(acts, []);
  enter({ keyCode: 13 });
  assert.deepEqual(acts, [{ act: 'send', text: '池' }]);
});

test('an empty wish is not sent', async () => {
  const { acts, find, press } = await panel(ask);
  find('textarea').value = '  \n';
  press('Go');
  assert.deepEqual(acts, []);
});

test('examples say which one was pressed', async () => {
  const { acts, press } = await panel(ask);
  press('Write a list');
  press('×');
  assert.deepEqual(acts, [{ act: 'example', i: 1 }, { act: 'close' }]);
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

test('dots hop from the moment a task is sent until something else moves or the answer is there', async () => {
  const { find, show } = await panel(ask);
  assert.equal(find('.dots'), null);
  const hops = async (view) => (await show({ view: { ...work, ...view } }), Boolean(find('.dots')));
  assert.equal(await hops({}), true);
  assert.equal(await hops({ log: [step({ status: 'run' })] }), false);
  assert.equal(await hops({ log: [step()] }), true);
  assert.equal(await hops({ confirm: { label: 'Writing a.txt' } }), false);
  assert.equal(await hops({ phase: 'done', result: 'All done' }), false);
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
  assert.equal(find('.said').className, 'said result');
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

test('the picker offers every helper by name', async () => {
  const { acts, press } = await open(mountPicker, { view: { names: { goose: 'Berta', booh: 'Sir Booh', raccoon: 'Lord Loot' } } });
  press('Berta');
  press('Sir Booh');
  press('Lord Loot');
  assert.deepEqual(acts, ['goose', 'booh', 'raccoon'].map((helper) => ({ act: 'pick', helper })));
});

test('the menu sorts what makes sense at the moment into errands, toys and the program', async () => {
  const acts = ['meme', 'tidy', 'laser', 'sound', 'settings'];
  const menu = await open(mountMenu, { view: { name: 'Lady Honk', acts, sound: true } });
  const labels = () => [...menu.el.querySelectorAll('button')].map((b) => b.textContent);
  assert.deepEqual(labels(), ['Bring me a meme', 'Tidy up', 'Laser pointer', 'Sound off', 'Settings']);
  assert.deepEqual([...menu.el.querySelectorAll('p')].map((p) => p.textContent), ['Lady Honk', 'Toys']);
  menu.press('Tidy up');
  menu.press('Laser pointer');
  assert.deepEqual(menu.acts, [{ act: 'tidy' }, { act: 'laser' }]);
  await menu.show({ view: { name: 'Lady Honk', acts: ['sound', 'settings', 'quit'], sound: false } });
  assert.deepEqual(labels(), ['Sound on', 'Settings', 'Quit']);
  assert.equal(menu.el.querySelectorAll('p').length, 1);
});

const letter = { from: 'Board', title: 'Two answers', text: '# Is it done?\n\nYes, see https://example.com/a.\n\nOne more line.', state: 'open' };

test('a letter shows its headings and links and goes back as read', async () => {
  const { acts, el, find, press } = await panel({ phase: 'letter', letter });
  assert.equal(find('.title').textContent, 'BoardTwo answers');
  assert.deepEqual([...el.querySelectorAll('.said')].map((p) => [p.tagName, p.textContent]), [
    ['H2', 'Is it done?'],
    ['P', 'Yes, see https://example.com/a.'],
    ['P', 'One more line.'],
  ]);
  find('a').click();
  press('Read');
  assert.deepEqual(acts, [{ act: 'link', url: 'https://example.com/a' }, { act: 'read', note: '' }]);
});

test('a note goes along and stays in the field when it does not arrive', async () => {
  const { acts, find, press, show } = await panel({ phase: 'letter', letter });
  find('textarea').value = ' Thanks ';
  find('textarea').dispatchEvent(new page.Event('input'));
  await show({ view: { phase: 'letter', letter } });
  press('Send');
  assert.deepEqual(acts.at(-1), { act: 'read', note: 'Thanks' });
  await show({ view: { phase: 'letter', letter: { ...letter, state: 'sending' } } });
  assert.equal(find('.note button').disabled, true);
  await show({ view: { phase: 'letter', letter: { ...letter, state: 'failed' } } });
  assert.match(find('.err').textContent, /did not go through/);
  assert.equal(find('textarea').value, ' Thanks ');
  assert.equal(find('.note button').disabled, false);
});

/** Pulls at a grip of a bubble of 360 by 200. */
async function pull(grip, selector, x, y) {
  const { acts, find } = await open(mountPanel, { view: ask, grip });
  const box = find('.talk');
  Object.defineProperties(box, { offsetWidth: { value: 360 }, offsetHeight: { value: 200 } });
  const el = find(selector);
  el.setPointerCapture = () => {};
  const point = (type, screenX, screenY) => el.dispatchEvent(Object.assign(new page.Event(type, { bubbles: true }), { button: 0, screenX, screenY }));
  point('pointerdown', 500, 500);
  point('pointermove', 500 + x, 500 + y);
  await nextTick();
  const size = ['--wide', '--high'].map((name) => box.style.getPropertyValue(name));
  point('pointerup', 500 + x, 500 + y);
  return { size, acts };
}

test('the free corner pulls the bubble larger, whichever corner that is', async () => {
  const right = await pull([1, -1], '.corner', 40, -30);
  assert.deepEqual(right.size, ['400px', '230px']);
  assert.deepEqual(right.acts.map(({ act }) => act), ['resize']);
  assert.deepEqual((await pull([-1, 0.5], '.corner', -40, 30)).size, ['400px', '260px']);
});

test('an edge changes one side only, and the bubble stays large enough to use', async () => {
  assert.deepEqual((await pull([1, 1], '.grip.x', 40, 90)).size, ['400px', '']);
  assert.deepEqual((await pull([1, 1], '.corner', -900, -900)).size, ['280px', '150px']);
});

test('a double click lets the bubble pick its own size again', async () => {
  const { acts, find } = await open(mountPanel, { view: ask, grip: [1, 1] });
  find('.corner').dispatchEvent(new page.Event('dblclick', { bubbles: true }));
  assert.deepEqual(acts, [{ act: 'resize', size: [] }]);
});

test('she hears when somebody starts an answer to a letter and when it is wiped out again', async () => {
  const { acts, find } = await panel({ phase: 'letter', letter });
  const type = async (text) => {
    find('textarea').value = text;
    find('textarea').dispatchEvent(new page.Event('input', { bubbles: true }));
    await nextTick();
  };
  await type('T');
  await type('Th');
  await type('');
  assert.deepEqual(acts, [{ act: 'writes', on: true }, { act: 'writes', on: false }]);
});
