import assert from 'node:assert/strict';
import { readFile } from 'node:fs/promises';
import { test } from 'node:test';
import { Window } from 'happy-dom';
import { nextTick } from 'vue';

const page = new Window();
Object.assign(globalThis, { window: page, document: page.document, localStorage: page.localStorage, FormData: page.FormData });
for (const name of ['Document', 'Element', 'HTMLElement', 'SVGElement', 'MathMLElement', 'Node', 'ShadowRoot']) globalThis[name] = page[name];
globalThis.CSS = { supports: () => true };
// A real one would keep the test running.
globalThis.BroadcastChannel = class {
  postMessage() {}
};
const { fetch: load } = globalThis;
globalThis.fetch = async (url) => (String(url).startsWith('blob:') ? load(url) : new Response(await readFile(url)));
localStorage.setItem('goose-settings', JSON.stringify({ language: 'en' }));
const { mountMenu, mountPanel, mountPicker } = await import('../src/ui/ui.js');
const { change } = await import('../src/store.js');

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
// The one of happy-dom knows only files of its own.
globalThis.FileReader = class {
  async readAsDataURL(file) {
    this.result = `data:${file.type};base64,${Buffer.from(await file.arrayBuffer()).toString('base64')}`;
    this.onload();
  }
};
const image = (sides, type = 'image/png') => new File([sides], 'shot', { type });
const file = (name, contents = 'milk', type = '') => new File([contents], name, { type });
const parcel = (name, contents = 'milk', kind = '') => ({ name, kind, data: btoa(contents) });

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

const ask = { phase: 'ask', name: 'Lady Honk', demo: false };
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

test('the field for a wish has nothing below it but the button for files and the one that sends', async () => {
  const { acts, el, press } = await panel(ask);
  const buttons = [...el.querySelectorAll('.ask > :not(header) button')].map((b) => [b.parentElement.className, b.textContent, Boolean(b.querySelector('svg path'))]);
  assert.deepEqual(buttons, [['row end', 'Attach', true], ['row end', 'Go', true]]);
  assert.ok(el.querySelector('form.stacked'));
  press('×');
  assert.deepEqual(acts, [{ act: 'close' }]);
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
  assert.deepEqual(line(), [['Attach', true], ['New task', true], ['Close', true], ['Send', true]]);
  press('New task');
  press('Close');
  assert.deepEqual(acts, [{ act: 'new' }, { act: 'close' }]);
  await show({ view: work });
  assert.deepEqual(line(), [['Attach', true], ['Stop', true], ['Send', true]]);
});

const made = { file: 'goose.png', url: 'data:image/png;base64,AA==' };

test('a picture she made stands in the talk with its name', async () => {
  const log = [step({ label: 'Painting a picture' }), { kind: 'picture', ...made }];
  const { find, show } = await panel({ ...work, log });
  assert.deepEqual([find('.log .made img').src, find('.log .made img').alt], [made.url, 'goose.png']);
  assert.equal(find('.log .made figcaption').textContent, 'goose.png');
  await show({ view: { ...work, earlier: [{ prompt: 'A goose', pictures: [], answer: 'There.', made: [made], failed: false }] } });
  assert.equal(find('.earlier .made img').src, made.url);
});

test('the history names a picture she made without showing it', async () => {
  const { find } = await panel(ask, [{ at: 0, from: null, prompt: 'A goose', pictures: [], answer: 'There.', made: [{ file: 'goose.png' }], failed: false, note: '' }]);
  find('.clock').click();
  await until(() => find('.history'));
  find('.history .fold').click();
  await until(() => find('.history .made'));
  assert.equal(find('.history .made').textContent, 'goose.png');
  assert.equal(find('.history img'), null);
});

test('a question about a picture says that it can cost something', async () => {
  const { find } = await panel({ ...work, confirm: { label: 'Painting a picture', detail: 'A goose', note: 'Most services charge for each picture.' } });
  assert.match(find('.confirm').textContent, /A goose.*Most services charge/);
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

test('while a question is open the field asks for a better idea', async () => {
  const { acts, find, press, show } = await panel({ ...work, confirm: { label: 'Writing a.txt' } });
  assert.equal(find('textarea').placeholder, 'Or say what to do instead');
  await type(find('textarea'), 'Write b.txt');
  press('Send');
  assert.deepEqual(acts.at(-1), { act: 'send', text: 'Write b.txt' });
  await show({ view: work });
  assert.equal(find('textarea').placeholder, 'Write back');
});

test('what was said to a question stands between the steps', async () => {
  const log = [step({ status: 'skip' }), { kind: 'told', text: 'Read b.txt' }, step({ label: 'Reading b.txt' })];
  const { el, find } = await panel({ ...work, log });
  assert.deepEqual([...find('.log').children].map((part) => part.tagName), ['OL', 'H2', 'OL']);
  assert.equal(find('.log h2').textContent, 'Read b.txt');
  assert.equal(el.querySelectorAll('.steps li').length, 2);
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
  const { el, find, show } = await panel({ ...work, earlier, next: { prompt: 'The shed too', pictures: [], files: [] } });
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

const answer = (result, more) => panel({ ...work, phase: 'done', result, ...more });

test('an answer shows its headings, lists, code and emphasis', async () => {
  const { find } = await answer('# Tidy\n\nMoved **two** files, *not* ~~three~~:\n\n1. `a.txt`\n2. b\n   - c\n\n```sh\nls <dir>\n```\n\n- [x] done\n- [ ] open');
  assert.equal(
    find('.result').innerHTML,
    '<h2>Tidy</h2><p>Moved <strong>two</strong> files, <em>not</em> <del>three</del>:</p>' +
      '<ol start="1"><li><code>a.txt</code></li><li>b<ul><li>c</li></ul></li></ol>' +
      '<pre>ls &lt;dir&gt;</pre><ul><li class="task">☑ done</li><li class="task">☐ open</li></ul>',
  );
});

test('a table in an answer has its head and its columns where they were put', async () => {
  const { el, find } = await answer('| File | Size |\n|---|--:|\n| **a** | 2 |');
  assert.deepEqual([...el.querySelectorAll('.result th')].map((cell) => cell.textContent), ['File', 'Size']);
  assert.equal(find('.result td strong').textContent, 'a');
  assert.deepEqual([...el.querySelectorAll('.result td')].map((cell) => cell.style.textAlign), ['', 'right']);
});

test('a link in an answer opens outside and tells where it leads', async () => {
  const { acts, el } = await answer('See [the shop](https://example.com/a) or https://example.com/b. ![A cat](https://example.com/c.png)');
  const links = [...el.querySelectorAll('.result a')];
  assert.deepEqual(links.map((a) => [a.textContent, a.title]), [
    ['the shop', 'https://example.com/a'],
    ['https://example.com/b', 'https://example.com/b'],
    ['A cat', 'https://example.com/c.png'],
  ]);
  for (const a of links) a.click();
  assert.deepEqual(acts.map((act) => act.url), links.map((a) => a.title));
  assert.equal(el.querySelector('.result img'), null);
});

test('only addresses of web pages become links', async () => {
  for (const text of ['[a](javascript:alert(1))', '[a](file:///etc/hosts)', 'me@example.com']) {
    const { find } = await answer(text);
    assert.equal(find('.result a'), null);
    assert.equal(find('.result').textContent, text);
  }
});

test('paths and single lines in an answer stay as they were written', async () => {
  const { find } = await answer('In \\\\SERVER\\code\nand snake\\_case');
  assert.equal(find('.result').innerHTML, '<p>In \\\\SERVER\\code<br>and snake_case</p>');
});

test('a line above a list that has only begun is no heading', async () => {
  const { find } = await panel({ ...work, draft: 'Two things:\n-' });
  assert.equal(find('.draft').querySelector('h2, h3'), null);
});

test('an answer that is nested without end is shown as it is', async () => {
  for (const deep of [1000, 20000]) {
    const text = `${'>'.repeat(deep)}a`;
    const { find } = await answer(text);
    assert.equal(find('.result').textContent, text);
  }
});

test('what went wrong is shown word for word', async () => {
  const { find } = await answer('No access to *.txt or *.md', { failed: true });
  assert.equal(find('.err').textContent, 'No access to *.txt or *.md');
});

test('earlier answers, thoughts, remarks and the history show the same formatting', async () => {
  const exchange = { prompt: 'Hi', pictures: [], answer: '**bold**', failed: false };
  const log = [{ kind: 'say', text: '**bold**' }];
  const { el, find } = await panel({ ...work, log, draft: '**bold**', thoughts: '**bold**', earlier: [exchange] }, [{ ...exchange, at: 1 }]);
  if (!find('.thoughts .said')) find('.thoughts button').click();
  await nextTick();
  assert.equal(el.querySelectorAll('strong').length, 4);
  find('.clock').click();
  await until(() => find('.history'));
  find('.history .fold').click();
  await nextTick();
  assert.equal(find('.history strong').textContent, 'bold');
});

const said = (at, more) => ({ at, from: null, prompt: `Question ${at}`, pictures: [], answer: `**Answer ${at}**`, failed: false, note: '', ...more });
/** One from an older version without a number, a talk of two rounds around it, and a letter. */
const past = () => [said(1, { talk: 1 }), said(2), said(3, { from: 'Board', prompt: 'News', note: 'Thanks' }), said(4, { talk: 1 })];

async function history(view, exchanges = past()) {
  const bubble = await panel(view, exchanges);
  bubble.find('.clock').click();
  await until(() => bubble.find('.history'));
  const rows = [...bubble.el.querySelectorAll('.history > li')];
  return { ...bubble, rows, resume: (row) => row.querySelector('.act') };
}

test('the history shows each talk once, by its first question and the latest first', async () => {
  const { rows } = await history(ask);
  assert.deepEqual(rows.map((row) => row.querySelector('h2').textContent), ['Question 1', 'News', 'Question 2']);
  assert.match(rows[0].querySelector('small').textContent, /Rounds: 2$/);
  assert.match(rows[2].querySelector('small').textContent, /Rounds: 1$/);
});

test('a talk in the history unfolds to everything that was said in it', async () => {
  const { rows: [row] } = await history(ask);
  assert.equal(row.querySelector('.said'), null);
  row.querySelector('.fold').click();
  await nextTick();
  assert.equal(row.querySelector('.fold').getAttribute('aria-expanded'), 'true');
  assert.deepEqual([...row.querySelectorAll('h2, .said strong')].map((el) => el.textContent), ['Question 1', 'Answer 1', 'Question 4', 'Answer 4']);
});

test('a talk that began with files alone goes by their names', async () => {
  const { rows: [row], find } = await history(ask, [said(1, { prompt: '', files: ['a.pdf', 'b.txt'] })]);
  assert.equal(row.querySelector('h2').textContent, 'a.pdf, b.txt');
  assert.equal(row.querySelector('.shots'), null);
  row.querySelector('.fold').click();
  await nextTick();
  assert.deepEqual([...row.querySelectorAll('.files li')].map((li) => li.title), ['a.pdf', 'b.txt']);
  assert.equal(find('.files button'), null);
});

test('a talk that began with a picture alone shows it', async () => {
  const { rows: [row] } = await history(ask, [said(1, { prompt: '', pictures: ['data:,a'] })]);
  assert.equal(row.querySelector('h2').textContent, 'Your picture');
  assert.ok(row.querySelector('.shots img'));
});

test('an old talk goes on with one click and all its rounds, also one without a number', async () => {
  const { acts, find, rows, resume, show } = await history(ask);
  resume(rows[2]).click();
  resume(rows[0]).click();
  const [, two, , four] = past();
  assert.deepEqual(acts, [{ act: 'resume', talk: 2, rounds: [two] }, { act: 'resume', talk: 1, rounds: [past()[0], four] }]);
  await show({ view: { ...done, talk: 1 } });
  assert.equal(find('.history'), null);
  assert.equal(page.document.activeElement, find('textarea'));
});

test('a letter in the history can be read at once and is no talk to go on with', async () => {
  const { rows: [, letter], resume } = await history(ask);
  assert.equal(resume(letter), null);
  assert.equal(letter.querySelector('.said').textContent, 'Answer 3');
  assert.equal(letter.querySelector('blockquote').textContent, 'Thanks');
});

const answers = (row) => [...row.querySelectorAll('.answer')];
const quoted = (el) => [...el.querySelectorAll('.about')].map((about) => [about.querySelector('small').textContent, about.querySelector('p').textContent]);

test('every message in the history can be answered', async () => {
  const { rows } = await history(ask);
  assert.deepEqual(rows.map((row) => answers(row).map((b) => b.textContent)), [[], ['Write back'], []]);
  rows[0].querySelector('.fold').click();
  await nextTick();
  assert.equal(answers(rows[0]).length, 4);
  assert.ok(answers(rows[0]).every((b) => b.querySelector('svg path')));
});

test('the answer to a message goes out with it and into its talk', async () => {
  const { acts, find, rows, show, press } = await history(ask);
  rows[0].querySelector('.fold').click();
  await nextTick();
  answers(rows[0])[1].click();
  assert.deepEqual(acts.splice(0), [{ act: 'resume', talk: 1, rounds: [past()[0], past()[3]] }]);
  await show({ view: { ...done, name: 'Lady Honk', talk: 1 } });
  assert.deepEqual(quoted(find('.reply')), [['Lady Honk', 'Answer 1']]);
  assert.equal(page.document.activeElement, find('textarea'));
  assert.deepEqual(acts.splice(0), [{ act: 'writes', on: true }]);
  find('textarea').value = 'Since when?';
  press('Send');
  assert.deepEqual(acts.splice(0, 1), [{ act: 'send', text: 'Since when?', about: { from: null, own: false, text: '**Answer 1**' } }]);
  await nextTick();
  assert.equal(find('.reply .about'), null);
});

test('own words and those of the talk in the bubble can be answered too', async () => {
  const { acts, find, rows } = await history({ ...work, talk: 1 });
  rows[0].querySelector('.fold').click();
  await nextTick();
  answers(rows[0])[0].click();
  await nextTick();
  assert.equal(find('.history'), null);
  assert.deepEqual(acts, [{ act: 'writes', on: true }]);
  assert.deepEqual(quoted(find('.reply')), [['You', 'Question 1']]);
});

test('the answer to a letter begins a talk of its own', async () => {
  const { acts, find, rows, show, press } = await history({ ...done, talk: 1 });
  answers(rows[1])[0].click();
  assert.deepEqual(acts.splice(0), [{ act: 'new' }]);
  await show({ view: ask });
  acts.length = 0;
  assert.deepEqual(quoted(find('.ask')), [['Board', 'News\nAnswer 3']]);
  find('textarea').value = 'Since when?';
  press('Go');
  assert.deepEqual(acts, [{ act: 'send', text: 'Since when?', about: { from: 'Board', own: false, text: 'News\n\n**Answer 3**' } }]);
});

test('while she works neither a letter nor another talk can be answered', async () => {
  const { rows } = await history({ ...work, talk: 1 });
  rows[0].querySelector('.fold').click();
  rows[2].querySelector('.fold').click();
  await nextTick();
  assert.deepEqual(rows.map((row) => answers(row).map((b) => b.disabled)), [[false, false, false, false], [true], [true, true]]);
});

/** Picks the answer of the talk that rested longest. */
async function refer({ el, find }) {
  find('.clock').click();
  await until(() => find('.history'));
  const row = el.querySelector('.history > li:last-child');
  row.querySelector('.fold').click();
  await nextTick();
  answers(row)[1].click();
  await nextTick();
}

test('the message to answer can be taken out again', async () => {
  const bubble = await panel({ ...done, talk: 2 }, past());
  await refer(bubble);
  bubble.find('.reply .about button').click();
  await nextTick();
  assert.equal(bubble.find('.about'), null);
  assert.equal(page.document.activeElement, bubble.find('textarea'));
  assert.deepEqual(bubble.acts, [{ act: 'writes', on: true }, { act: 'writes', on: false }]);
});

test('a new task forgets which message was to be answered', async () => {
  const bubble = await panel({ ...done, talk: 2 }, past());
  await refer(bubble);
  bubble.press('New task');
  await bubble.show({ view: ask });
  assert.equal(bubble.find('.about'), null);
});

test('a message without words goes by its files or pictures', async () => {
  const bare = [said(1, { prompt: '', files: ['a.pdf', 'b.txt'], answer: '', made: [{ file: 'goose.png' }] }), said(2, { prompt: '', pictures: ['data:,a'] })];
  for (const [row, at, words] of [[1, 0, 'a.pdf, b.txt'], [1, 1, 'goose.png'], [0, 0, 'Your picture']]) {
    const { find, rows, show } = await history(ask, bare);
    rows[row].querySelector('.fold').click();
    await nextTick();
    answers(rows[row])[at].click();
    await show({ view: { ...done, talk: 2 - row } });
    assert.equal(quoted(find('.reply'))[0][1], words);
  }
});

test('the bubble and the history show which message was answered, in plain words', async () => {
  const about = { from: 'Board', own: false, text: '# News\n\n- **It** [froze](https://example.com)\n- `today`\n\n| a | b |\n|---|---|\n| c | d |' };
  const words = ['Board', 'News\nIt froze\ntoday\na b\nc d'];
  const round = said(1, { about });
  const view = { ...work, about, earlier: [round], next: { prompt: 'And?', pictures: [], files: [], about } };
  const { el, find } = await panel(view, [round, said(2, { talk: 1, about })]);
  assert.deepEqual(quoted(el), [words, words, words]);
  assert.equal(find('.about button'), null);
  find('.clock').click();
  await until(() => find('.history'));
  assert.deepEqual(quoted(find('.history')), [words]);
  find('.history .fold').click();
  await nextTick();
  assert.deepEqual(quoted(find('.history')), [words, words]);
});

test('while she works no other talk can go on', async () => {
  const { acts, find, rows, resume } = await history({ ...work, talk: 1 });
  assert.deepEqual([resume(rows[0]).disabled, resume(rows[2]).disabled], [false, true]);
  resume(rows[0]).click();
  await nextTick();
  assert.equal(find('.history'), null);
  assert.deepEqual(acts, []);
});

test('one old talk takes the place of another in the bubble', async () => {
  const { find, rows, resume, show } = await history({ ...done, talk: 1 });
  resume(rows[2]).click();
  await show({ view: { ...done, talk: 2, result: 'Answer 2' } });
  assert.equal(find('.history'), null);
  assert.equal(find('.result').textContent, 'Answer 2');
});

test('what was typed before an old talk came back is still there', async () => {
  const { find, show } = await panel(ask);
  await type(find('textarea'), 'And the shed?');
  await show({ view: { ...done, talk: 1 } });
  assert.equal(find('textarea').value, 'And the shed?');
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

test('the menu marks her mode and the arrow keys go along the others', async () => {
  const acts = ['quiet', 'normal', 'steroids', 'sound', 'settings'];
  const menu = await open(mountMenu, { view: { name: 'Lady Honk', acts, sound: true, mode: 'normal' } });
  const modes = [...menu.find('[role=radiogroup]').children];
  assert.equal(menu.find('[role=radiogroup]').getAttribute('aria-label'), 'How bad should it get?');
  assert.deepEqual(modes.map((b) => b.getAttribute('aria-label')), ['Quiet', 'Normal', 'On steroids']);
  assert.deepEqual(modes.map((b) => b.getAttribute('aria-checked')), ['false', 'true', 'false']);
  assert.deepEqual(modes.map((b) => b.tabIndex), [-1, 0, -1]);
  const key = (name) => page.document.activeElement.dispatchEvent(new page.KeyboardEvent('keydown', { key: name, bubbles: true, cancelable: true }));
  modes[1].focus();
  key('ArrowRight');
  assert.equal(page.document.activeElement, modes[2]);
  key('ArrowRight');
  assert.equal(page.document.activeElement, modes[0]);
  assert.deepEqual(menu.acts, []);
  modes[0].click();
  assert.deepEqual(menu.acts, [{ act: 'quiet' }]);
});

const letter = { from: 'Board', title: 'Two answers', text: '# Is it done?\n\nYes, see https://example.com/a.\n\nOne more line.', state: 'open' };

test('a letter shows its headings and links and goes back as read', async () => {
  const { acts, el, find, press } = await panel({ phase: 'letter', letter });
  assert.equal(find('.title').textContent, 'BoardTwo answers');
  assert.deepEqual([...find('.said').children].map((p) => [p.tagName, p.textContent]), [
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
  assert.deepEqual(right.acts, [{ act: 'keep', settings: { bubble: [400, 230] } }]);
  assert.deepEqual((await pull([-1, 0.5], '.corner', -40, 30)).size, ['400px', '260px']);
});

test('the bubble follows only a pointer that moved, also when several moves arrive as one', async () => {
  const { find } = await open(mountPanel, { view: ask, grip: [1, 1] }, shelf());
  const box = find('.talk');
  layOut(box);
  const el = find('.corner');
  el.setPointerCapture = () => {};
  const point = async (type, to, by, merged = []) => {
    const move = (to, by) => ({ button: 0, pointerType: 'mouse', screenX: to, screenY: to, movementX: by, movementY: by });
    el.dispatchEvent(Object.assign(new page.Event(type), move(to, by), { getCoalescedEvents: () => merged.map((one) => move(...one)) }));
    await nextTick();
    return ['--wide', '--high'].map((name) => box.style.getPropertyValue(name));
  };
  await point('pointerdown', 0, 0);
  assert.deepEqual(await point('pointermove', 90, 90), ['450px', '290px']);
  assert.deepEqual(await point('pointermove', 40, 0), ['450px', '290px']);
  assert.deepEqual(await point('pointermove', 40, 0, [[95, 5], [100, 5], [40, 0]]), ['460px', '300px']);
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
  assert.deepEqual(acts.at(-1), { act: 'keep', settings: { bubble: [450, 290] } });
  await show({ view: { ...work, phase: 'done', result: 'Tidy.' }, grip: [1, 1] });
  assert.deepEqual(size(), ['450px', '', '290px']);
});

test('a bubble somebody pulled has a button that fits it to its text again', async () => {
  const { acts, find } = await open(mountPanel, { view: ask, grip: [1, 1] }, shelf());
  const box = find('.talk');
  layOut(box);
  assert.equal(find('.fit'), null);
  find('.corner').dispatchEvent(new page.KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
  await nextTick();
  assert.equal(box.style.getPropertyValue('--wide'), '384px');
  find('.fit').click();
  await nextTick();
  assert.deepEqual(['--most', '--wide', '--high'].map((name) => box.style.getPropertyValue(name)), ['', '', '']);
  assert.deepEqual(acts.at(-1), { act: 'keep', settings: { bubble: [] } });
  assert.equal(find('.fit'), null);
  assert.equal(page.document.activeElement, find('textarea'));
});

test('the field for a wish opens as tall as it was left, and nothing else does', async () => {
  const { acts, find, show } = await open(mountPanel, { view: ask, grip: [1, 1] }, shelf());
  const size = () => ['--most', '--high'].map((name) => find('.talk').style.getPropertyValue(name));
  layOut(find('.talk'));
  find('.corner').dispatchEvent(new page.KeyboardEvent('keydown', { key: 'ArrowDown', bubbles: true }));
  await nextTick();
  assert.deepEqual(acts.at(-1), { act: 'keep', settings: { bubble: [null, 224] } });
  await show({ view: work, grip: [1, 1] });
  assert.deepEqual(size(), ['', '']);
  find('.corner').dispatchEvent(new page.KeyboardEvent('keydown', { key: 'ArrowRight', bubbles: true }));
  await nextTick();
  assert.deepEqual(acts.at(-1), { act: 'keep', settings: { bubble: [384, 224] } });
  await show({ view: ask, grip: [1, 1] });
  assert.deepEqual(size(), ['384px', '224px']);
});

test('a field left tall comes back that way with the next start', async () => {
  change({ bubble: [420, 300] });
  const { find } = await panel(ask);
  change({ bubble: [] });
  assert.deepEqual(['--most', '--high'].map((name) => find('.talk').style.getPropertyValue(name)), ['420px', '300px']);
  assert.ok(find('.fit'));
});

test('a width kept from before can be given up from the history too', async () => {
  change({ bubble: [420] });
  const { find } = await panel(ask, talks);
  change({ bubble: [] });
  find('.clock').click();
  await until(() => find('.history'));
  find('.fit').click();
  await nextTick();
  assert.equal(find('.talk').style.getPropertyValue('--most'), '');
  assert.equal(page.document.activeElement, find('.clock'));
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

test('an answer with a picture begins at the picture, also once that has its size', async () => {
  const { find, show } = await panel(work);
  const box = find('.talk');
  const { prototype } = page.HTMLElement;
  const before = Object.getOwnPropertyDescriptor(prototype, 'offsetTop');
  let above = 100;
  Object.defineProperty(prototype, 'offsetTop', { configurable: true, get() { return this.className === 'made' ? above : 700; } });
  await show({ view: { ...work, phase: 'done', result: 'There.', log: [{ kind: 'picture', ...made }] } });
  assert.equal(box.scrollTop, 100);
  above = 200;
  find('.made img').dispatchEvent(new page.Event('load'));
  assert.equal(box.scrollTop, 200);
  box.scrollTop = 50;
  find('.made img').dispatchEvent(new page.Event('load'));
  assert.equal(box.scrollTop, 50);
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

const chips = (el) => [...el.querySelectorAll('.files li')];
/** Picks files in the dialog of the system, or closes it without any. */
function choose(find, files) {
  const dialog = find('input[type=file]');
  Object.defineProperty(dialog, 'files', { value: files, configurable: true });
  dialog.dispatchEvent(new page.Event(files.length ? 'change' : 'cancel'));
}

test('the clip opens the dialog of the system, and what is picked goes along with the task', async () => {
  const { acts, el, find, press, show } = await panel(ask);
  const clip = find('.clip');
  assert.deepEqual([clip.type, clip.title, clip.getAttribute('aria-label')], ['button', 'Attach photos or files', 'Attach photos or files']);
  let opened = 0;
  find('input[type=file]').click = () => opened++;
  clip.click();
  assert.equal(opened, 1);
  choose(find, [file('list.txt'), image('10x10'), file('report.pdf', 'pages', 'application/pdf')]);
  assert.equal(page.document.activeElement, find('textarea'));
  await until(() => chips(el).length === 2 && find('.shots img'));
  press('Go');
  assert.deepEqual(acts.filter(({ act }) => act === 'send'), [{
    act: 'send',
    text: '',
    pictures: [{ url: 'data:image/png;10x10', small: 'data:image/jpeg;10x10' }],
    files: [parcel('list.txt'), parcel('report.pdf', 'pages', 'application/pdf')],
  }]);
  await nextTick();
  assert.equal(find('.files'), null);
  await show(null);
});

test('she stays while the dialog is open and as long as a file is not sent', async () => {
  const { acts, el, find, show } = await panel({ ...work, phase: 'done', result: 'Done.' });
  const writes = async () => (await nextTick(), acts.at(-1));
  find('input[type=file]').click = () => {};
  find('.clip').click();
  assert.deepEqual(await writes(), { act: 'writes', on: true });
  choose(find, []);
  assert.deepEqual(await writes(), { act: 'writes', on: false });
  hand('drop', [file('list.txt')]);
  await until(() => chips(el).length);
  assert.deepEqual(await writes(), { act: 'writes', on: true });
  await show(null);
});

test('a file has its whole name as a title and can be taken out again', async () => {
  const { acts, el, find, press, show } = await panel(ask);
  const long = 'The minutes of the meeting by the pond, second draft.docx';
  hand('paste', [file(long), file('empty.txt', '')]);
  await until(() => chips(el).length === 2);
  const [first] = chips(el);
  assert.deepEqual([first.title, first.querySelector('bdi').textContent], [long, 'The minutes of the…draft.docx']);
  assert.equal(first.querySelector('button').getAttribute('aria-label'), `Remove ${long}`);
  first.querySelector('button').click();
  await nextTick();
  assert.equal(page.document.activeElement, find('textarea'));
  press('Go');
  assert.deepEqual(acts[0].files, [parcel('empty.txt', '')]);
  await show(null);
});

test('files show with what was said, now, before and up next', async () => {
  const earlier = [{ prompt: 'Look', pictures: [], files: ['a.txt'], answer: 'Yes.', failed: false }];
  const { el, show } = await panel({ ...work, earlier, files: ['b.txt'], next: { prompt: '', pictures: [], files: ['c.txt'] } });
  assert.deepEqual(chips(el).map((li) => li.title), ['a.txt', 'b.txt', 'c.txt']);
  assert.equal(el.querySelector('.files button'), null);
  await show(null);
});

test('a picture nobody can open and one too many go along as files', async () => {
  const { el, find, show } = await panel(ask);
  hand('drop', [image('raw', 'image/tiff')]);
  await until(() => chips(el).length === 1);
  assert.equal(find('.err'), null);
  hand('drop', Array.from({ length: 5 }, () => image('10x10')));
  await until(() => chips(el).length === 2);
  assert.equal(el.querySelectorAll('.shots li').length, 4);
  assert.match(find('.err').textContent, /four pictures/i);
  await show(null);
});

test('eight things are enough, together with those that wait already', async () => {
  const next = { prompt: '', pictures: ['data:,a'], files: ['a.txt', 'b.txt'] };
  const { el, find, show } = await panel({ ...work, next });
  hand('drop', Array.from({ length: 6 }, (_, i) => file(`${i}.txt`)));
  await until(() => el.querySelectorAll('.reply .files li').length === 5);
  assert.match(find('.err').textContent, /eight/i);
  await show(null);
});

test('a file that is too large, too heavy with the others or not there is turned down by its name', async () => {
  const { el, find, show } = await panel(ask);
  const large = (name, size) => Object.defineProperty(file(name), 'size', { value: size });
  hand('drop', [large('film.mkv', 21 * 2 ** 20)]);
  await until(() => find('.err'));
  assert.match(find('.err').textContent, /film\.mkv/);
  const { FileReader } = globalThis;
  globalThis.FileReader = class {
    readAsDataURL({ name }) {
      if (name === 'folder') return this.onerror();
      this.result = `data:;base64,${'A'.repeat((18 * 2 ** 20 * 4) / 3)}`;
      this.onload();
    }
  };
  hand('drop', [file('folder')]);
  await until(() => find('.err')?.textContent.includes('folder'));
  hand('drop', ['a.zip', 'b.zip', 'c.zip'].map((name) => file(name)));
  await until(() => find('.err')?.textContent.includes('c.zip'));
  assert.deepEqual(chips(el).map((li) => li.title), ['a.zip', 'b.zip']);
  globalThis.FileReader = FileReader;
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
  const [note, task] = el.querySelectorAll('.history > li');
  task.querySelector('.fold').click();
  await nextTick();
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
