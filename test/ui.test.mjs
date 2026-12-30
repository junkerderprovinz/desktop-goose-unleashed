import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { Window } from 'happy-dom';
import { nextTick } from 'vue';

const page = new Window();
Object.assign(globalThis, { window: page, document: page.document, localStorage: page.localStorage, FormData: page.FormData });
for (const name of ['Document', 'Element', 'HTMLElement', 'SVGElement', 'MathMLElement', 'Node', 'ShadowRoot']) globalThis[name] = page[name];
// A real one would keep the test running.
globalThis.BroadcastChannel = class {
  postMessage() {}
};
const { fetch: load } = globalThis;
globalThis.fetch = async (url) => (String(url).startsWith('blob:') ? load(url) : new Response(await readFile(url)));
localStorage.setItem('goose-settings', JSON.stringify({ language: 'en' }));
const { mountMenu, mountPanel, mountPicker } = await import('../src/ui/ui.js');

// happy-dom paints nothing, so a file names the sides of its picture and a canvas tells what became of it.
globalThis.Image = class {
  async decode() {
    const sides = await (await fetch(this.src)).text();
    if (!/^\d+x\d+$/.test(sides)) throw new Error('no picture');
    [this.naturalWidth, this.naturalHeight] = sides.split('x').map(Number);
  }
};
const createElement = page.document.createElement.bind(page.document);
page.document.createElement = (name, ...more) => {
  if (name !== 'canvas') return createElement(name, ...more);
  const canvas = { getContext: () => ({ drawImage() {}, fillRect() {} }) };
  canvas.toDataURL = (type) => `data:${type};${Math.trunc(canvas.width)}x${Math.trunc(canvas.height)}`;
  return canvas;
};
const image = (sides, type = 'image/png') => new File([sides], 'shot', { type });

async function until(done) {
  for (let i = 0; i < 100 && !done(); i++) await new Promise((resolve) => setTimeout(resolve, 5));
  assert.ok(done());
}

async function open(mount, props, always) {
  const el = page.document.createElement('section');
  page.document.body.append(el);
  const acts = [];
  const view = mount(el, (act) => acts.push(act), always);
  await view.show(props);
  const press = (text) => [...el.querySelectorAll('button')].find((b) => b.textContent === text).click();
  return { el, acts, press, show: view.show, find: (selector) => el.querySelector(selector) };
}
const shelf = (history = []) => ({ book: { read: async () => history, clear: async () => (history = []) } });
const panel = (view, history) => open(mountPanel, { view }, shelf(history));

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
  const { acts, find, press, show } = await panel({ phase: 'lock', prompt: 'Tidy up', wrongPassword: false });
  assert.equal(page.document.activeElement, find('input'));
  assert.equal(find('.err'), null);
  find('input').value = ' secret ';
  press('Go');
  assert.deepEqual(acts, [{ act: 'password', text: ' secret ' }]);
  await show({ view: { phase: 'lock', wrongPassword: true } });
  assert.match(find('.err').textContent, /Wrong/);
});

test('a password nobody has to give for a task takes no keys away from the page', async () => {
  const { find } = await panel({ phase: 'lock', prompt: '', pictures: [], wrongPassword: false });
  assert.notEqual(page.document.activeElement, find('input'));
});

test('the panel changes its language as soon as the words are there', async () => {
  const { find } = await panel(work);
  const { fetch } = globalThis;
  const arrives = Promise.withResolvers();
  globalThis.fetch = async (url) => (await arrives.promise, fetch(url));
  const { change } = await import('../src/store.js');
  change({ language: 'de' });
  await nextTick();
  assert.equal(find('.state').textContent, 'On it');
  arrives.resolve();
  const { working } = JSON.parse(await readFile(new URL('../src/words/de.json', import.meta.url)));
  await until(() => find('.state').textContent === working);
  globalThis.fetch = fetch;
  change({ language: 'en' });
  await until(() => find('.state').textContent === 'On it');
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

test('what can be done with an answer stands in one line with the button that sends, each with its glyph', async () => {
  const { acts, el, press, show } = await panel({ ...work, phase: 'done', result: 'All tidy.' });
  const line = () => [...el.querySelectorAll('form .row > button')].map((b) => [b.textContent, Boolean(b.querySelector('svg path'))]);
  assert.deepEqual(line(), [['New task', true], ['Close', true], ['Send', true]]);
  press('New task');
  press('Close');
  assert.deepEqual(acts, [{ act: 'new' }, { act: 'close' }]);
  await show({ view: work });
  assert.deepEqual(line(), [['Stop', true], ['Send', true]]);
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
  assert.deepEqual([...find('.confirm').querySelectorAll('button')].map((b) => b.textContent.trim()), ['Better not', 'Yes to all', 'Yes, go ahead']);
  ['Yes, go ahead', 'Better not', 'Yes to all'].forEach(press);
  assert.deepEqual(acts, [{ act: 'allow' }, { act: 'deny' }, { act: 'trust' }]);
});

test('one yes answers one question, also with a double click or a key held down', async () => {
  const { acts, find, show } = await panel({ ...work, confirm: { label: 'Writing a.txt' } });
  const yes = () => find('.confirm .primary');
  const click = (detail) => yes().dispatchEvent(new page.MouseEvent('click', { detail, bubbles: true, cancelable: true }));
  const enter = (repeat) => yes().dispatchEvent(new page.KeyboardEvent('keydown', { key: 'Enter', repeat, bubbles: true, cancelable: true }));
  click(1);
  await show({ view: { ...work, confirm: { label: 'Delete b.txt' } } });
  click(2);
  assert.deepEqual(acts, [{ act: 'allow' }]);
  assert.deepEqual([enter(true), enter(false)], [false, true]);
  click(1);
  assert.equal(acts.length, 2);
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

const type = async (el, text) => {
  el.value = text;
  el.dispatchEvent(new page.Event('input', { bubbles: true }));
  await nextTick();
};
const done = { ...work, phase: 'done', result: 'All done', failed: false };

test('every answer has a field to write back', async () => {
  const { acts, find, press } = await panel(done);
  assert.equal(find('textarea').placeholder, 'Write back');
  await type(find('textarea'), ' And the shed? ');
  press('Send');
  assert.deepEqual(acts.at(-1), { act: 'send', text: 'And the shed?' });
});

test('what is being written stays there when she finishes in the meantime', async () => {
  const { acts, find, press, show } = await panel(work);
  await type(find('textarea'), 'And the shed?');
  await show({ view: done });
  assert.equal(find('textarea').value, 'And the shed?');
  press('Send');
  await nextTick();
  assert.equal(find('textarea').value, '');
  assert.deepEqual(acts, [{ act: 'writes', on: true }, { act: 'send', text: 'And the shed?' }, { act: 'writes', on: false }]);
});

test('the talk so far stands above the task, and what waits stands below it', async () => {
  const earlier = [{ prompt: 'Is it raining?', pictures: [], answer: 'Yes.', failed: false }];
  const { el, find, show } = await panel({ ...work, earlier, next: { prompt: 'The shed too', pictures: [] } });
  assert.deepEqual([...el.querySelectorAll('.talk h2')].map((h) => h.textContent), ['Is it raining?', 'Tidy up', 'The shed too']);
  assert.equal(find('.earlier .said').textContent, 'Yes.');
  assert.equal(find('.next small').textContent, 'Up next');
  await show({ view: { ...done, earlier } });
  assert.equal(find('.next'), null);
  assert.equal(el.querySelectorAll('.result').length, 1);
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

/** happy-dom lays nothing out, so the bubble is 360 by 200 until it is pulled. */
function layOut(box) {
  const side = (name, own) => ({ get: () => parseInt(box.style.getPropertyValue(name), 10) || own });
  Object.defineProperties(box, { offsetWidth: side('--wide', 360), offsetHeight: side('--high', 200) });
}

/** Pulls at a grip of the bubble. */
async function pull(grip, selector, x, y, zoom) {
  const { acts, find } = await open(mountPanel, { view: ask, grip }, { ...shelf(), zoom });
  const box = find('.talk');
  layOut(box);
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
  assert.deepEqual(right.acts, [{ act: 'keep', settings: { bubble: [400] } }]);
  assert.deepEqual((await pull([-1, 0.5], '.corner', -40, 30)).size, ['400px', '260px']);
});

test('the corner stays under the pointer on a page that is zoomed', async () => {
  assert.deepEqual((await pull([1, -0.5], '.corner', 50, -50, () => 1.25)).size, ['400px', '280px']);
});

test('an edge changes one side only, and the bubble stays large enough to use', async () => {
  assert.deepEqual((await pull([1, 1], '.grip.x', 40, 90)).size, ['400px', '']);
  assert.deepEqual((await pull([1, 1], '.corner', -900, -900)).size, ['280px', '150px']);
});

test('a double click lets the bubble pick its own size again', async () => {
  const { acts, find } = await open(mountPanel, { view: ask, grip: [1, 1] }, shelf());
  find('.corner').dispatchEvent(new page.Event('dblclick', { bubbles: true }));
  assert.deepEqual(acts, [{ act: 'keep', settings: { bubble: [] } }]);
});

test('a bubble that was pulled keeps that size only until it shows something else', async () => {
  const { acts, find, show } = await open(mountPanel, { view: ask, grip: [1, 1] }, shelf());
  const box = find('.talk');
  layOut(box);
  const pull = async (selector) => {
    const el = find(selector);
    el.setPointerCapture = () => {};
    for (const [type, to] of [['pointerdown', 0], ['pointermove', 90], ['pointerup', 90]]) {
      el.dispatchEvent(Object.assign(new page.Event(type), { button: 0, screenX: to, screenY: to }));
      await nextTick();
    }
  };
  const size = () => ['--most', '--wide', '--high'].map((name) => box.style.getPropertyValue(name));
  await pull('.corner');
  assert.deepEqual(size(), ['450px', '450px', '290px']);
  await show({ view: work, grip: [1, 1] });
  assert.deepEqual(size(), ['450px', '', '']);
  await pull('.grip.y');
  assert.deepEqual(size(), ['450px', '', '290px']);
  assert.deepEqual(acts.at(-1), { act: 'keep', settings: { bubble: [450] } });
  await show({ view: { ...work, phase: 'done', result: 'Tidy.' }, grip: [1, 1] });
  assert.deepEqual(size(), ['450px', '', '290px']);
});

test('an answer can be read while it is being written, and the dots keep hopping below it', async () => {
  const { find, show } = await panel({ ...work, draft: 'It will' });
  assert.equal(find('.draft').textContent, 'It will');
  assert.equal(find('.draft').nextElementSibling.className, 'dots');
  await show({ view: { ...work, draft: 'It will rain.' } });
  assert.equal(find('.draft').textContent, 'It will rain.');
  await show({ view: { ...work, phase: 'done', result: 'It will rain.' } });
  assert.equal(find('.draft'), null);
  assert.equal(find('.result').textContent, 'It will rain.');
});

test('a growing answer stays at its first line until somebody scrolls, but a question comes into sight', async () => {
  const { find, show } = await panel(work);
  const box = find('.talk');
  Object.defineProperty(box, 'scrollHeight', { get: () => 900 });
  const { prototype } = page.HTMLElement;
  const before = Object.getOwnPropertyDescriptor(prototype, 'offsetTop');
  Object.defineProperty(prototype, 'offsetTop', { configurable: true, get: () => 300 });
  await show({ view: { ...work, draft: 'It' } });
  assert.equal(box.scrollTop, 300);
  await show({ view: { ...work, draft: 'It will' } });
  assert.equal(box.scrollTop, 300);
  box.scrollTop = 420;
  await show({ view: { ...work, draft: 'It will rain' } });
  assert.equal(box.scrollTop, 420);
  await show({ view: { ...work, phase: 'done', result: 'It will rain.' } });
  assert.equal(box.scrollTop, 420);
  await show({ view: { ...work, confirm: { label: 'Delete a.txt' } } });
  assert.equal(box.scrollTop, 900);
  Object.defineProperty(prototype, 'offsetTop', before);
});

test('thoughts lie folded above the answer, and whoever opens them finds them open the next time', async () => {
  const { acts, find } = await panel({ ...work, thoughts: 'Clouds.', draft: 'Yes' });
  const button = find('.thoughts button');
  assert.equal(button.textContent.trim(), 'Thoughts');
  assert.equal(button.getAttribute('aria-expanded'), 'false');
  assert.equal(find('.thoughts .said'), null);
  button.click();
  await nextTick();
  assert.equal(find('.thoughts .said').textContent, 'Clouds.');
  assert.deepEqual(acts, [{ act: 'keep', settings: { thoughts: true } }]);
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

/** Pastes or drops files, and says whether the panel took care of them. */
function hand(type, files, types = ['Files']) {
  const e = new page.Event(type, { bubbles: true, cancelable: true });
  e[type === 'paste' ? 'clipboardData' : 'dataTransfer'] = { files, types };
  page.document.body.dispatchEvent(e);
  return e.defaultPrevented;
}

test('a pasted picture is shown small above the field and goes along with the task', async () => {
  const { acts, el, find, press, show } = await panel(ask);
  assert.equal(hand('paste', [image('4000x1000')]), true);
  await until(() => find('.shots img'));
  assert.equal(find('.shots img').getAttribute('src'), 'data:image/jpeg;240x60');
  find('textarea').value = 'What is this?';
  press('Go');
  const picture = { url: 'data:image/png;2000x500', small: 'data:image/jpeg;240x60' };
  assert.deepEqual(acts, [{ act: 'send', text: 'What is this?', pictures: [picture] }]);
  await show({ view: { ...work, pictures: [picture.small] } });
  assert.equal(el.querySelectorAll('.shots img').length, 1);
  assert.equal(find('.shots button'), null);
  await show(null);
});

test('a dropped picture needs no words, and a photo stays a JPEG', async () => {
  const { acts, find, press, show } = await panel(ask);
  assert.equal(hand('drop', [image('800x600', 'image/jpeg')]), true);
  await until(() => find('.shots img'));
  press('Go');
  assert.equal(acts[0].text, '');
  assert.equal(acts[0].pictures[0].url, 'data:image/jpeg;800x600');
  await show(null);
});

test('a picture can be taken out again', async () => {
  const { acts, el, find, press, show } = await panel(ask);
  hand('paste', [image('10x10'), image('20x20')]);
  await until(() => el.querySelectorAll('.shots li').length === 2);
  find('.shots button').click();
  await nextTick();
  assert.equal(page.document.activeElement, find('textarea'));
  press('Go');
  assert.deepEqual(acts[0].pictures.map(({ url }) => url), ['data:image/png;20x20']);
  await show(null);
});

test('four pictures are enough, and a file that is no picture is turned down', async () => {
  const { el, find, show } = await panel(ask);
  hand('drop', [image('text', 'application/pdf')]);
  await until(() => find('.err'));
  assert.match(find('.err').textContent, /cannot open that/);
  hand('drop', Array.from({ length: 5 }, () => image('10x10')));
  await until(() => el.querySelectorAll('.shots li').length === 4);
  assert.match(find('.err').textContent, /Four pictures/);
  await show(null);
});

test('text from an office program stays text although a picture of it comes along', async () => {
  const { find, show } = await panel(ask);
  assert.equal(hand('paste', [image('10x10')], ['text/plain', 'text/html', 'Files']), false);
  assert.equal(hand('paste', [], ['text/plain']), false);
  await new Promise((resolve) => setTimeout(resolve, 20));
  assert.equal(find('.shots'), null);
  await show(null);
});

test('a file dropped where there is no field does not take the place of the page', async () => {
  const { find, show } = await panel({ phase: 'lock' });
  assert.equal(hand('drop', [image('10x10')]), true);
  await new Promise((resolve) => setTimeout(resolve, 20));
  assert.equal(find('.shots'), null);
  await show(null);
});

const talks = [
  { at: 0, from: null, prompt: 'Tidy up', pictures: ['data:image/jpeg;base64,AA=='], answer: 'All tidy.', failed: false, note: '' },
  { at: 1e12, from: 'Board', prompt: 'An answer', pictures: [], answer: '# Done?\n\nSee https://example.com/a.', failed: false, note: 'Thanks' },
];

test('the history opens and closes from the head and leaves what is in the field alone', async () => {
  const { acts, el, find, show } = await panel(ask, talks);
  find('textarea').value = 'Half a sen';
  find('textarea').dispatchEvent(new page.Event('input', { bubbles: true }));
  find('.clock').click();
  await until(() => find('.history'));
  assert.equal(find('.title').textContent, 'History');
  assert.equal(find('.clock').getAttribute('aria-pressed'), 'true');
  const [task, note] = el.querySelectorAll('.history > li');
  assert.match(task.textContent, /Tidy up.*All tidy\./);
  assert.ok(task.querySelector('img'));
  assert.deepEqual([note.querySelector('blockquote').textContent, note.querySelectorAll('h2').length], ['Thanks', 2]);
  note.querySelector('a').click();
  assert.deepEqual(acts, [{ act: 'link', url: 'https://example.com/a' }]);
  find('.clock').click();
  await until(() => find('textarea'));
  assert.equal(find('textarea').value, 'Half a sen');
  await show(null);
});

test('a second press on the same button empties the history', async () => {
  const { find, show } = await panel(ask, talks);
  find('.clock').click();
  await until(() => find('.history'));
  const eraser = find('.row button');
  const press = async () => (eraser.click(), await nextTick(), eraser.textContent);
  assert.equal(await press(), 'Really delete?');
  page.document.body.dispatchEvent(new page.Event('pointerdown', { bubbles: true }));
  await nextTick();
  assert.equal(eraser.textContent, 'Delete history');
  await press();
  await press();
  await until(() => find('.none'));
  assert.equal(find('.history'), null);
  assert.equal(page.document.activeElement, find('.clock'));
  await show(null);
});

test('an open history makes way for a question and for the answer', async () => {
  const { find, show } = await panel(work, talks);
  const look = async () => {
    find('.clock').click();
    await until(() => find('.history'));
  };
  await look();
  await show({ view: { ...work, confirm: { label: 'Writing a.txt' } } });
  await until(() => find('.confirm'));
  await look();
  await show({ view: { ...work, phase: 'done', result: 'All done' } });
  await until(() => find('.result'));
  await show(null);
});

test('nobody reads the history before the password', async () => {
  const { find } = await panel({ phase: 'lock', wrongPassword: false }, talks);
  assert.equal(find('.clock'), null);
});
