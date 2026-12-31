// Lays the goose over a strange page and does with the pointer what people do. A stand-in takes the
// place of wasm/goose.js: it has a single box and writes down what it is told.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { everywhere, publish, root } from './browsers.mjs';

const standIn = `export default async () => {};
window.told = [];
window.deeds = [];
window.box = [100, 100, 100, 80];
window.robbed = false;
window.seat = undefined;
window.sway = undefined;
window.cursor = 'grab';
const quiet = ['constructor', 'fonts', 'pointer', 'settings', 'resize', 'memes', 'picture'];
export class Shell {
  constructor(canvas, opening) {
    window.opening = JSON.parse(opening);
    return new Proxy(this, { get: (shell, name) => shell[name] ?? ((...args) => quiet.includes(name) || window.told.push([name, ...args])) });
  }
  pointer(...at) { window.pointer = at; }
  clock(duty) { window.duty = duty; }
  calm(calm) { window.calm = calm; }
  dark(dark) { window.dark = dark; }
  step() { return window.deeds.length ? JSON.stringify(window.deeds.splice(0)) : undefined; }
  draw() { return []; }
  reach() { return new Float64Array(window.box); }
  robbed() { return window.robbed; }
  cursor() { return window.cursor; }
  seat() { return window.seat; }
  sway() { return window.sway; }
}`;

const dashboard = `<!doctype html><title>Dashboard</title>
<style>body { margin: 0 } iframe { position: absolute; left: 50px; top: 50px; width: 400px; height: 300px; border: 0 } button { position: absolute; left: 600px; top: 100px }</style>
<iframe src="inner.html"></iframe><button onclick="window.clicks = (window.clicks ?? 0) + 1">Lights</button>
<script src="http://goose.test/overlay.js"></script>`;
const inner = `<!doctype html><body style="margin: 0; height: 300px; background: #cde" onclick="parent.inside = (parent.inside ?? 0) + 1">A frame of the page`;

const settings = { helper: 'goose', language: 'en', night: false, sound: false };
const question = { phase: 'ask', name: 'Lady Honk', prompt: '', log: [], demo: false };
const src = join(root, 'src');

async function open(browser, address, { saved = settings, ...options } = {}) {
  const context = await browser.newContext({ viewport: { width: 900, height: 600 }, ...options });
  await context.addInitScript((saved) => location.host === 'goose.test' && localStorage.setItem('goose-settings', JSON.stringify(saved)), saved);
  await publish(context, 'http://goose.test', src, { '/wasm/goose.js': standIn });
  await publish(context, 'http://dash.test', src, { '/index.html': dashboard, '/inner.html': inner });
  const page = await context.newPage();
  const errors = [];
  page.on('pageerror', (e) => errors.push(e));
  await page.goto(address);
  const frame = address.includes('dash') ? await (await page.waitForSelector('iframe[title=Goose]')).contentFrame() : page.mainFrame();
  await frame.waitForFunction(() => document.querySelector('#reach')?.style.clipPath, null, { timeout: 5000 });
  await page.waitForTimeout(200);
  return {
    page,
    frame,
    errors,
    // What the page around her frame sees takes a moment to reach her.
    told: async () => {
      await frame.waitForFunction(() => window.told.length, null, { timeout: 1000 }).catch(() => {});
      await page.waitForTimeout(100);
      return frame.evaluate(() => window.told.splice(0));
    },
    ask: (...deed) => frame.evaluate((deed) => void window.deeds.push(deed), deed),
    set: (values) => frame.evaluate((values) => void Object.assign(window, values), values),
  };
}

for (const [where, address] of [['over a page', 'http://dash.test/'], ['on her own page', 'http://goose.test/']]) {
  everywhere(`${where} only her box takes the pointer`, async (browser) => {
    const { page, told, errors } = await open(browser, address);
    await page.mouse.click(150, 140);
    assert.deepEqual(await told(), [['press', 150, 140], ['release', 150, 140]]);
    await page.mouse.click(150, 300);
    assert.deepEqual(await told(), []);
    assert.deepEqual(errors, []);
  });

  everywhere(`${where} she can be carried out of her box`, async (browser) => {
    const { page, told } = await open(browser, address);
    await page.mouse.move(150, 140);
    await page.mouse.down();
    await page.mouse.move(400, 300, { steps: 5 });
    await page.mouse.move(700, 500, { steps: 5 });
    await page.mouse.up();
    assert.deepEqual(await told(), [['press', 150, 140], ['release', 700, 500]]);
  });

  everywhere(`${where} a right click brings up the menu and a click elsewhere puts it away`, async (browser) => {
    const { page, frame, told, ask } = await open(browser, address);
    await page.mouse.click(150, 140, { button: 'right' });
    assert.deepEqual(await told(), [['rightClick', 150, 140]]);
    const menu = { x: 150, y: 140, name: 'Lady Honk', acts: ['meme', 'tidy', 'sound', 'settings'] };
    await ask('menu', menu);
    await frame.locator('.menu button').first().click();
    assert.deepEqual(await told(), [['menu', 'meme']]);
    await ask('menu', menu);
    await frame.locator('.menu').waitFor();
    await page.mouse.click(700, 400);
    await frame.locator('.menu').waitFor({ state: 'hidden' });
  });

  everywhere(`${where} the panel sits where she says and passes on what is typed`, async (browser) => {
    const { page, frame, told, ask, set } = await open(browser, address);
    await ask('panel', question);
    await frame.waitForFunction(() => window.told.length);
    const [[what, width]] = await told();
    assert.deepEqual([what, width], ['panelSize', 360]);
    await set({ seat: [300, 200, 'M0 0H360V200H0Z', 1, 1] });
    await frame.waitForTimeout(400);
    const box = await frame.locator('.panel').boundingBox();
    assert.deepEqual([box.x, box.y], [300, 200]);
    await page.mouse.click(400, 270);
    await page.keyboard.type('Honk');
    await page.keyboard.press('Enter');
    assert.deepEqual((await told()).filter(([name]) => name === 'panel'), [['panel', '{"act":"send","text":"Honk"}']]);
    await page.keyboard.press('Escape');
    assert.deepEqual(await told(), [['escape']]);
  });
}

everywhere('the page and its frames stay usable around her', async (browser) => {
  const { page } = await open(browser, 'http://dash.test/');
  await page.mouse.click(300, 250);
  await page.mouse.click(150, 140);
  await page.mouse.move(620, 110);
  await page.waitForTimeout(100);
  await page.mouse.click(620, 110);
  assert.deepEqual(await page.evaluate(() => [window.inside, window.clicks]), [1, 1]);
});

everywhere('a pointer she walks under is hers without a move', async (browser) => {
  const { page, told, set } = await open(browser, 'http://dash.test/');
  await page.mouse.move(300, 250);
  await set({ box: [280, 230, 50, 50] });
  await page.waitForTimeout(200);
  await page.mouse.down();
  await page.mouse.up();
  assert.deepEqual(await told(), [['press', 300, 250], ['release', 300, 250]]);
  assert.equal(await page.evaluate(() => window.inside), undefined);
});

everywhere('while she has the pointer the page shows none, and any click buys it back', async (browser) => {
  const { page, told, set } = await open(browser, 'http://dash.test/');
  const cursor = () => page.evaluate(() => getComputedStyle(document.querySelector('button')).cursor);
  await set({ robbed: true, box: [] });
  await page.waitForTimeout(200);
  assert.equal(await cursor(), 'none');
  await page.mouse.click(700, 400);
  assert.deepEqual(await told(), [['press', 700, 400], ['release', 700, 400]]);
  await set({ robbed: false });
  await page.waitForTimeout(200);
  assert.notEqual(await cursor(), 'none');
});

everywhere('a finger reaches her with the first tap', async (browser) => {
  const { page, frame, told, ask } = await open(browser, 'http://dash.test/', { hasTouch: true });
  await page.touchscreen.tap(150, 140);
  assert.deepEqual(await told(), [['press', 150, 140], ['release', 150, 140]]);
  await page.touchscreen.tap(620, 110);
  assert.equal(await page.evaluate(() => window.clicks), 1);
  await page.waitForTimeout(100);
  await ask('menu', { x: 400, y: 400, name: 'Lady Honk', acts: ['tidy', 'sound', 'settings'] });
  await frame.locator('.menu').waitFor();
  await page.waitForTimeout(100);
  const { x, y } = await frame.locator('.menu button').first().boundingBox();
  await page.touchscreen.tap(x + 10, y + 10);
  assert.deepEqual(await told(), [['menu', 'tidy']]);
});

everywhere('a finger needs one tap for her and one for the field in the panel', async (browser) => {
  const { page, frame, told, ask, set } = await open(browser, 'http://dash.test/', { hasTouch: true });
  await page.touchscreen.tap(150, 140);
  assert.deepEqual(await told(), [['press', 150, 140], ['release', 150, 140]]);
  await set({ seat: [300, 200, 'M0 0H360V200H0Z', 1, 1] });
  await ask('panel', question);
  const field = frame.locator('.panel textarea');
  await field.waitFor();
  await field.evaluate((el) => el.addEventListener('click', () => (window.taps = (window.taps ?? 0) + 1)));
  await page.waitForTimeout(100);
  const { x, y } = await field.boundingBox();
  await page.touchscreen.tap(x + 20, y + 10);
  await page.waitForTimeout(100);
  assert.equal(await frame.evaluate(() => window.taps), 1);
  await page.touchscreen.tap(700, 400);
  await page.waitForTimeout(100);
  await page.touchscreen.tap(620, 110);
  assert.equal(await page.evaluate(() => window.clicks), 1);
});

// Posts everything overlay.js could say, for the middle of every button and field and for points all over the frame.
async function pretend(page, frame) {
  const spots = await frame.evaluate(() => {
    const all = [...document.querySelectorAll('button, input, select, textarea, a, [role]'), ...document.getElementById('ui').shadowRoot.querySelectorAll('button, textarea, input')];
    return all.map((el) => el.getBoundingClientRect()).filter((r) => r.width).map((r) => [r.x + r.width / 2, r.y + r.height / 2]);
  });
  assert.ok(spots.length);
  await page.evaluate((spots) => {
    for (let x = 5; x < innerWidth; x += 30) for (let y = 5; y < innerHeight; y += 30) spots.push([x, y]);
    const { contentWindow } = document.querySelector('iframe[title=Goose]');
    for (const [x, y] of spots) {
      for (const touch of [true, false]) {
        for (const type of ['pointermove', 'pointerdown', 'pointerup', 'click']) contentWindow.postMessage({ type, x, y, cursor: '', hers: true, touch, tap: true }, '*');
      }
    }
  }, spots);
}

everywhere('a script on the page can touch her but press no button', async (browser) => {
  const { page, frame, told, ask, set } = await open(browser, 'http://dash.test/');
  const saved = () => frame.evaluate(() => localStorage.getItem('goose-settings'));
  const before = await saved();
  const herself = async () => {
    const all = await told();
    assert.ok(all.length);
    assert.deepEqual(all.filter(([name]) => !['press', 'release', 'panelSize'].includes(name)), []);
  };
  await set({ seat: [300, 200, 'M0 0H360V200H0Z', 1, 1] });
  await ask('panel', question);
  await frame.locator('.panel textarea').fill('rm -rf bread');
  await pretend(page, frame);
  await herself();
  await ask('panel', { ...question, phase: 'work', prompt: 'Tidy up', confirm: { label: 'Bash', path: '', detail: 'rm -rf bread' } });
  await frame.locator('.panel .confirm button').first().waitFor();
  await pretend(page, frame);
  await herself();
  await ask('panel', null);
  // Pressing her puts the menu away, so she keeps out of it.
  await set({ box: [] });
  await ask('menu', { x: 400, y: 300, name: 'Lady Honk', acts: ['meme', 'tidy', 'sound', 'settings'] });
  await frame.locator('.menu').waitFor();
  await page.waitForTimeout(200);
  await pretend(page, frame);
  assert.deepEqual(await told(), []);
  assert.ok(await frame.locator('.menu').isVisible());
  assert.equal(await frame.locator('.window.settings').count(), 0);
  await ask('openSettings');
  await frame.locator('.window.settings #settings button').first().waitFor();
  await pretend(page, frame);
  assert.deepEqual(await told(), []);
  assert.equal(await frame.locator('.window.settings').count(), 1);
  assert.equal(await saved(), before);
});

everywhere('a script on the page picks no helper', async (browser) => {
  const { page, frame, told } = await open(browser, 'http://dash.test/', { saved: { ...settings, helper: null } });
  await frame.locator('.picker button').first().waitFor();
  await pretend(page, frame);
  assert.ok((await told()).every(([name]) => name !== 'poke'));
  assert.ok(await frame.locator('.picker').isVisible());
});

everywhere('she picks her cursor and hears of the wishes for less motion and dark windows', async (browser) => {
  const { page, frame, told, set } = await open(browser, 'http://goose.test/', { reducedMotion: 'reduce', colorScheme: 'dark' });
  const cursor = () => frame.evaluate(() => getComputedStyle(document.getElementById('reach')).cursor);
  assert.equal(await cursor(), 'grab');
  await set({ cursor: 'pointer' });
  await page.waitForTimeout(100);
  assert.equal(await cursor(), 'pointer');
  const wishes = () => page.evaluate(() => [window.calm, window.dark]);
  assert.deepEqual(await wishes(), [true, true]);
  await page.emulateMedia({ reducedMotion: 'no-preference', colorScheme: 'light' });
  await page.waitForTimeout(100);
  assert.deepEqual(await wishes(), [false, false]);
  assert.deepEqual(await told(), []);
});

everywhere('without a helper she asks for one', async (browser) => {
  const { page, told, frame } = await open(browser, 'http://goose.test/', { saved: { ...settings, helper: null } });
  await frame.locator('.picker button').nth(1).click();
  assert.deepEqual(await told(), [['poke', 'honk']]);
  assert.equal(await page.evaluate(() => JSON.parse(localStorage.getItem('goose-settings')).helper), 'booh');
  await frame.locator('.picker').waitFor({ state: 'hidden' });
});

everywhere('she shoves the pretend window and remembers what she is told to', async (browser) => {
  const { page, told, ask } = await open(browser, 'http://goose.test/');
  await ask('askFront');
  const [[what, [left]]] = await told();
  assert.deepEqual([what, left], ['front', 198]);
  await ask('moveWindow', 250);
  await ask('keep', 'goose-steps', '{"px":1}');
  await page.waitForTimeout(100);
  assert.equal(await page.evaluate(() => document.querySelector('#backdrop .window').getBoundingClientRect().left), 250);
  await page.reload();
  await page.waitForFunction(() => window.opening);
  assert.deepEqual(await page.evaluate(() => window.opening.memory), { 'goose-steps': '{"px":1}' });
});

everywhere('the settings open in a window of the page', async (browser) => {
  const { page, ask, errors } = await open(browser, 'http://goose.test/');
  await ask('openSettings');
  await page.locator('.window.settings #settings *').first().waitFor();
  await page.locator('.window.settings .bar button').click();
  assert.equal(await page.locator('.window.settings').count(), 0);
  assert.deepEqual(errors, []);
});

everywhere('a brain that starts with npx says that it needs Node.js', async (browser) => {
  const { page, ask, errors } = await open(browser, 'http://goose.test/');
  await ask('openSettings');
  await page.getByRole('button', { name: 'Brain' }).click();
  await page.getByRole('button', { name: 'Connect' }).first().click();
  await page.getByText('Codex CLI', { exact: true }).click();
  await page.getByText('Needs Node.js (nodejs.org) on this computer.').waitFor();
  assert.deepEqual(errors, []);
});

everywhere('the real one starts without a complaint', async (browser) => {
  const context = await browser.newContext();
  await publish(context, 'http://goose.test', src);
  await publish(context, 'http://goose.test/wasm', join(root, 'target/pages'));
  const page = await context.newPage();
  const complaints = [];
  page.on('pageerror', (e) => complaints.push(String(e)));
  // Own recordings are looked for, and hardly anybody has some.
  const usual = (m) => m.location().url.includes('/sounds/own/');
  page.on('console', (m) => ['error', 'warning'].includes(m.type()) && !usual(m) && complaints.push(m.text()));
  await page.goto('http://goose.test/');
  await page.locator('.picker button').first().click();
  await page.waitForTimeout(1500);
  assert.deepEqual(complaints, []);
});

everywhere('on her own page the desktop sways with her', async (browser) => {
  const { page, set } = await open(browser, 'http://goose.test/');
  const desktop = page.locator('#backdrop');
  await set({ sway: [0, 1, -1, 0, 620, 30] });
  await page.waitForTimeout(100);
  const { x, y, width, height } = await desktop.boundingBox();
  assert.deepEqual([x, y, width, height].map(Math.round), [20, 30, 600, 900]);
  await set({ sway: undefined });
  await page.waitForTimeout(100);
  assert.equal(await desktop.evaluate((el) => el.style.transform), '');
});

everywhere('a poltergeist throws the things on the desktop about', async (browser) => {
  const { page, ask, errors } = await open(browser, 'http://goose.test/');
  const places = () => page.locator('#backdrop > .icon, #backdrop > .window').evaluateAll((all) => all.map((el) => el.getBoundingClientRect().y));
  const before = await places();
  await ask('haunt');
  await page.waitForTimeout(1600);
  const after = await places();
  assert.equal(after.length, 4);
  after.forEach((y, i) => assert.ok(Math.abs(y - before[i]) > 5, `${i}: ${before[i]} ${y}`));
  assert.deepEqual(errors, []);
});

/** Drops a picture of these sides somewhere on the page. */
const dropPicture = (frame, width, height) =>
  frame.evaluate(async ([width, height]) => {
    const canvas = new OffscreenCanvas(width, height);
    canvas.getContext('2d').fillRect(0, 0, width / 2, height);
    const dataTransfer = new DataTransfer();
    dataTransfer.items.add(new File([await canvas.convertToBlob()], 'shot.png', { type: 'image/png' }));
    document.body.dispatchEvent(new DragEvent('drop', { bubbles: true, cancelable: true, dataTransfer }));
  }, [width, height]);

everywhere('the bubble is as large as what it shows', async (browser) => {
  const { ask, frame, set, page } = await open(browser, 'http://goose.test/', { saved: { ...settings, bubble: [716, 674] } });
  await set({ seat: [20, 20, 'M0 0L9 9Z', 1, 1] });
  const size = async (view) => {
    await ask('panel', null);
    await frame.locator('.talk').waitFor({ state: 'hidden' });
    await ask('panel', view);
    await frame.locator('.talk').waitFor();
    return frame.locator('.talk').evaluate((el) => [el.offsetWidth, el.offsetHeight, el.scrollHeight - el.clientHeight]);
  };
  const letter = (text) => ({ ...question, phase: 'letter', letter: { from: 'Board', title: 'News', text, state: 'open' } });
  const short = await size(letter('Done.'));
  const longer = await size(letter('The backup ran through tonight, and every single file is where it belongs.'));
  const long = await size(letter('The backup ran through tonight, and every single file is where it belongs. '.repeat(9)));
  const endless = await size(letter('The backup ran through tonight.\n\n'.repeat(60)));
  assert.equal(short[0], 360);
  assert.ok(short[1] < 220, `${short}`);
  assert.ok(longer[0] > 440 && longer[0] < 716 && longer[1] < 220, `${longer}`);
  assert.equal(long[0], 716);
  assert.ok(long[1] > longer[1] && long[2] === 0, `${long}`);
  assert.equal(endless[1], 584);
  await ask('panel', { ...question, phase: 'done', prompt: 'Tidy up', earlier: [], result: 'All tidy.' });
  await frame.locator('.result').waitFor();
  assert.equal(await frame.locator('.talk').evaluate((el) => el.offsetWidth), 420);
  await page.close();
});

everywhere('the field takes all the room of a bubble that was pulled taller', async (browser) => {
  const { ask, frame, set, page } = await open(browser, 'http://goose.test/', { saved: { ...settings, bubble: [500, 420] } });
  await set({ seat: [20, 20, 'M0 0L9 9Z', 1, 1] });
  await ask('panel', question);
  const field = frame.locator('.talk textarea');
  await field.waitFor();
  assert.equal(await frame.locator('.talk').evaluate((el) => el.offsetHeight), 420);
  const [tall, below] = await field.evaluate((el) => [el.offsetHeight, el.closest('.talk').getBoundingClientRect().bottom - el.form.getBoundingClientRect().bottom]);
  assert.ok(tall > 250, `${tall}`);
  assert.ok(below < 30, `${below}`);
  await page.close();
});

everywhere('a long text scrolls in the field of a pulled bubble and leaves the buttons in sight', async (browser) => {
  const { ask, frame, set, page } = await open(browser, 'http://goose.test/', { saved: { ...settings, bubble: [500, 420] } });
  await set({ seat: [20, 20, 'M0 0L9 9Z', 1, 1] });
  await ask('panel', question);
  const field = frame.locator('.talk textarea');
  await field.fill('Tidy up the downloads.\n'.repeat(30));
  const hidden = await field.evaluate((el) => [el, el.closest('.talk')].map((box) => box.scrollHeight - box.clientHeight));
  assert.ok(hidden[0] > 100, `${hidden}`);
  assert.equal(hidden[1], 0);
  await page.close();
});

everywhere('the field grows with its text in a browser that leaves that to the page', async (browser) => {
  const { ask, frame, set, page } = await open(browser, 'http://goose.test/');
  await frame.evaluate(() => (CSS.supports = () => false));
  await set({ seat: [20, 20, 'M0 0L9 9Z', 1, 1] });
  await ask('panel', question);
  const field = frame.locator('.talk textarea');
  await field.waitFor();
  await field.evaluate((el) => {
    const sheet = document.createElement('style');
    sheet.textContent = '.panel textarea { field-sizing: fixed !important }';
    el.getRootNode().append(sheet);
  });
  const look = () => field.evaluate((el) => [el.offsetHeight, el.scrollHeight - el.clientHeight]);
  const [empty] = await look();
  await field.fill('Tidy up the downloads.\n'.repeat(5));
  const [full, hidden] = await look();
  assert.ok(full > empty + 40, `${empty} ${full}`);
  assert.equal(hidden, 0);
  await field.fill('');
  assert.equal((await look())[0], empty);
  await page.close();
});

everywhere('in a window of its own the whole talk stays as wide as the bubble', async (browser) => {
  const context = await browser.newContext();
  await publish(context, 'http://goose.test', src);
  await context.addInitScript(() => {
    window.__TAURI__ = { core: { invoke: async () => {} }, event: { listen: async (_, hear) => void (window.show = (payload) => hear({ payload })) } };
  });
  const page = await context.newPage();
  await page.goto('http://goose.test/window.html#panel');
  await page.waitForFunction(() => window.show);
  const text = 'The backup ran through tonight, and every single file is where it belongs. '.repeat(4);
  const exchange = { prompt: 'Did it work?', pictures: [], answer: text, failed: false };
  await page.evaluate((view) => window.show({ view }), {
    ...question, phase: 'work', prompt: 'And now?', earlier: [exchange, exchange], next: { prompt: text, pictures: [], files: [] },
  });
  await page.locator('.next').waitFor();
  const [inside, all] = await page.locator('.talk').evaluate((el) => [el.clientWidth, el.scrollWidth]);
  assert.equal(all, inside);
});

everywhere('a word without an end breaks instead of widening the bubble', async (browser) => {
  const { ask, frame, set } = await open(browser, 'http://goose.test/');
  await set({ seat: [20, 20, 'M0 0L9 9Z', 1, 1] });
  const word = 'C:\\'.padEnd(200, 'Honk');
  const log = [{ kind: 'step', label: word, status: 'ok' }, { kind: 'say', text: word }];
  await ask('panel', { ...question, phase: 'done', prompt: word, earlier: [], log, result: word });
  await frame.locator('.result').waitFor();
  const [inside, room] = await frame.locator('.talk').evaluate((el) => [el.scrollWidth, el.clientWidth]);
  assert.equal(inside, room);
});

everywhere('a picture she made is no wider than the bubble', async (browser) => {
  const { ask, frame, set } = await open(browser, 'http://goose.test/');
  await set({ seat: [20, 20, 'M0 0L9 9Z', 1, 1] });
  const url = 'data:image/svg+xml,<svg xmlns="http://www.w3.org/2000/svg" width="3000" height="900"/>';
  const log = [{ kind: 'picture', file: 'goose.png', url }];
  await ask('panel', { ...question, phase: 'done', prompt: 'A goose', earlier: [], log, result: 'There.' });
  await frame.locator('.made img').evaluate((img) => img.decode());
  const [inside, room] = await frame.locator('.talk').evaluate((el) => [el.scrollWidth, el.clientWidth]);
  assert.equal(inside, room);
});

everywhere('a command reads from left to right in Arabic as well', async (browser) => {
  const { ask, frame, set } = await open(browser, 'http://goose.test/', { saved: { ...settings, language: 'ar' } });
  await set({ seat: [20, 20, 'M0 0L9 9Z', 1, 1] });
  await ask('panel', { ...question, phase: 'work', prompt: 'Tidy up', earlier: [], confirm: { label: 'Bash', path: '/etc/', detail: './build/' } });
  await frame.locator('.confirm').waitFor();
  for (const selector of ['.path', 'pre']) {
    const [first, last] = await frame.locator(`.confirm ${selector}`).evaluate(({ firstChild: text }) =>
      [0, text.length - 1].map((at) => {
        const range = document.createRange();
        range.setStart(text, at);
        range.setEnd(text, at + 1);
        return range.getBoundingClientRect().x;
      }),
    );
    assert.ok(first < last, `${selector}: ${first} ${last}`);
  }
});

everywhere('every alphabet has its letters in her own typeface', async (browser) => {
  for (const [language, letter] of [['pl', 'ł'], ['ru', 'ж'], ['el', 'ω'], ['vi', 'ữ']]) {
    const { frame, page } = await open(browser, 'http://goose.test/', { saved: { ...settings, language } });
    const there = await frame.evaluate((letter) => {
      const wide = (font) => {
        const ctx = document.createElement('canvas').getContext('2d');
        ctx.font = `40px ${font}`;
        return ctx.measureText(letter).width;
      };
      return ['serif', 'monospace'].map((other) => wide(`"IBM Plex Sans Variable", ${other}`));
    }, letter);
    assert.equal(there[0], there[1], language);
    await page.context().close();
  }
});

everywhere('of two pages only one looks after the appointments', async (browser) => {
  const { page } = await open(browser, 'http://goose.test/');
  const other = await page.context().newPage();
  await other.goto('http://goose.test/');
  const duty = (of) => of.waitForFunction(() => window.duty !== undefined).then(() => of.evaluate(() => window.duty));
  assert.deepEqual([await duty(page), await duty(other)], [true, false]);
  await page.goto('about:blank');
  await other.waitForFunction(() => window.duty);
});

everywhere('Escape puts away the menu before the bubble', async (browser) => {
  const { page, frame, told, ask } = await open(browser, 'http://goose.test/');
  await ask('menu', { x: 150, y: 140, name: 'Lady Honk', acts: ['tidy'] });
  await frame.locator('.menu').waitFor();
  await page.keyboard.press('Escape');
  await frame.locator('.menu').waitFor({ state: 'hidden' });
  assert.deepEqual(await told(), []);
  await page.keyboard.press('Escape');
  assert.deepEqual(await told(), [['escape']]);
});

everywhere('the menu has her modes in one line, and the keys switch between them', async (browser) => {
  const { page, frame, told, ask } = await open(browser, 'http://goose.test/');
  await ask('menu', { x: 150, y: 140, name: 'Lady Honk', acts: ['quiet', 'normal', 'steroids', 'sound', 'settings'] });
  const modes = frame.locator('.menu [role=radio]');
  await modes.first().waitFor();
  const [quiet, normal, steroids] = await Promise.all([0, 1, 2].map((i) => modes.nth(i).boundingBox()));
  assert.ok(quiet.y === steroids.y && quiet.x < normal.x && normal.x < steroids.x);
  assert.equal(quiet.width, steroids.width);
  await modes.and(frame.locator('[aria-checked=true]')).focus();
  await page.keyboard.press('ArrowRight');
  await page.keyboard.press('Enter');
  assert.deepEqual(await told(), [['menu', 'steroids']]);
});

everywhere('the field grows with what is typed', async (browser, name) => {
  const { ask, frame } = await open(browser, 'http://goose.test/');
  await ask('panel', question);
  const height = () => frame.locator('.talk').evaluate((el) => el.offsetHeight);
  await frame.locator('.talk').waitFor();
  const before = await height();
  await frame.locator('.panel textarea').fill('one\ntwo\nthree\nfour\nfive');
  const grows = await frame.evaluate(() => CSS.supports('field-sizing', 'content'));
  if (name === 'chromium') assert.ok(grows);
  assert.equal((await height()) > before, grows);
});

everywhere('a picture dropped beside the bubble goes along, scaled down for the brain and again for the panel', async (browser) => {
  const { page, frame, told, ask, set, errors } = await open(browser, 'http://goose.test/');
  await ask('panel', question);
  await set({ seat: [300, 200, 'M0 0H360V200H0Z', 1, 1] });
  await frame.locator('.panel textarea').waitFor();
  await dropPicture(frame, 3000, 1500);
  await frame.locator('.shots img').waitFor();
  await page.keyboard.type('Honk');
  await page.keyboard.press('Enter');
  const [, json] = (await told()).find(([name]) => name === 'panel');
  const [{ url, small }] = JSON.parse(json).pictures;
  const sides = (url) => frame.evaluate(async (url) => {
    const picture = Object.assign(new Image(), { src: url });
    await picture.decode();
    return [picture.naturalWidth, picture.naturalHeight];
  }, url);
  assert.match(url, /^data:image\/png;base64,/);
  assert.match(small, /^data:image\/jpeg;base64,/);
  assert.deepEqual([await sides(url), await sides(small)], [[2000, 1000], [240, 120]]);
  assert.deepEqual(errors, []);
});

everywhere('what is picked with the clip goes along as it is', async (browser) => {
  const { page, frame, told, ask, set, errors } = await open(browser, 'http://goose.test/');
  await ask('panel', question);
  await set({ seat: [300, 200, 'M0 0H360V200H0Z', 1, 1] });
  await frame.locator('.panel textarea').fill('Read it');
  const [dialog] = await Promise.all([page.waitForEvent('filechooser'), frame.locator('.clip').click()]);
  assert.ok(dialog.isMultiple());
  await dialog.setFiles([
    { name: 'list.txt', mimeType: 'text/plain', buffer: Buffer.from('milk') },
    { name: 'nothing.bin', mimeType: 'application/octet-stream', buffer: Buffer.from('') },
  ]);
  await frame.locator('.files li').nth(1).waitFor();
  await page.keyboard.press('Enter');
  const [, json] = (await told()).find(([name]) => name === 'panel');
  assert.deepEqual(JSON.parse(json), {
    act: 'send',
    text: 'Read it',
    files: [{ name: 'list.txt', kind: 'text/plain', data: 'bWlsaw==' }, { name: 'nothing.bin', kind: 'application/octet-stream', data: '' }],
  });
  assert.deepEqual(errors, []);
});

everywhere('the buttons below the field stay in one line in the smallest bubble', async (browser) => {
  const talk = { phase: 'done', prompt: 'Tidy up', log: [], confirm: null, result: 'Done.', files: [`${'long '.repeat(30)}.txt`] };
  for (const language of ['nl', 'ru', 'fi', 'ar']) {
    const { frame, ask, set, page } = await open(browser, 'http://goose.test/', { saved: { ...settings, language, bubble: [280] } });
    await set({ seat: [20, 20, 'M0 0L9 9Z', 1, 1] });
    for (const view of [question, talk, { ...talk, phase: 'work', result: '' }]) {
      await ask('panel', view);
      await frame.locator(`.talk.${view.phase}`).waitFor();
      const [inside, room] = await frame.locator('.talk').evaluate((el) => [el.scrollWidth, el.clientWidth]);
      assert.equal(inside, room, `${language} ${view.phase}`);
      const tops = await frame.locator('.talk form .act').evaluateAll((all) => all.map((el) => el.getBoundingClientRect().top));
      assert.equal(new Set(tops).size, 1, `${language} ${view.phase}`);
      const field = await frame.locator('.talk textarea').boundingBox();
      const buttons = await frame.locator('.talk form .row').boundingBox();
      assert.ok(field.y + field.height <= buttons.y, `${language} ${view.phase}`);
      if (view === question) assert.ok(await frame.locator('.talk form .act span').evaluateAll((all) => all.every((el) => el.offsetWidth > 1)), language);
    }
    await page.context().close();
  }
});

everywhere('what was said stays on the page until a second press empties the history', async (browser) => {
  const { page, frame, ask, set } = await open(browser, 'http://goose.test/');
  await ask('remember', { at: 1e12, from: null, prompt: 'Tidy up', pictures: [], answer: 'All tidy.', failed: false, note: '' });
  await page.waitForTimeout(100);
  await page.reload();
  await frame.waitForFunction(() => document.querySelector('#reach')?.style.clipPath);
  await ask('panel', question);
  await set({ seat: [300, 200, 'M0 0H360V200H0Z', 1, 1] });
  await frame.locator('.clock').click();
  await frame.locator('.history .fold').click();
  assert.match(await frame.locator('.history').textContent(), /Tidy up.*All tidy\./);
  const eraser = frame.locator('.panel .row button');
  await eraser.click();
  assert.equal(await eraser.textContent(), 'Really delete?');
  await eraser.click();
  await frame.locator('.panel .none').waitFor();
  assert.equal(await frame.evaluate(() => localStorage.getItem('goose-history')), null);
});

everywhere('an old talk fits into the history at every width and goes on from there', async (browser) => {
  const talk = { at: 1e12, talk: 5, from: null, prompt: 'Where did you put the keys to the shed? '.repeat(9), pictures: [], answer: 'In the pond.', failed: false, note: '', about: { from: 'https://goose.test/'.repeat(9), own: false, text: 'Under_the_old_bench'.repeat(9) } };
  for (const language of ['de', 'ar']) {
    for (const width of [280, 360, 700]) {
      const { frame, ask, set, told, page } = await open(browser, 'http://goose.test/', { saved: { ...settings, language, bubble: [width] } });
      await ask('remember', talk);
      await ask('panel', question);
      await set({ seat: [20, 20, 'M0 0L9 9Z', 1, 1] });
      await frame.locator('.clock').click();
      await frame.locator('.history').waitFor();
      const [inside, room] = await frame.locator('.talk').evaluate((el) => [el.scrollWidth, el.clientWidth]);
      assert.equal(inside, room, `${language} ${width}`);
      const [title, button] = await Promise.all(['.fold', '.act'].map((part) => frame.locator(`.history ${part}`).boundingBox()));
      const beside = title.x + title.width <= button.x || button.x + button.width <= title.x;
      assert.ok(beside || title.y + title.height <= button.y, `${language} ${width}`);
      assert.ok(title.height < 60, `${title.height}`);
      await frame.locator('.fold').click();
      await frame.locator('.history .answer').first().waitFor();
      const [wide, space] = await frame.locator('.talk').evaluate((el) => [el.scrollWidth, el.clientWidth]);
      assert.equal(wide, space, `unfolded ${language} ${width}`);
      await frame.locator('.history .act').click();
      const [, json] = (await told()).find(([name]) => name === 'panel');
      assert.deepEqual(JSON.parse(json), { act: 'resume', talk: 5, rounds: [talk] });
      await page.context().close();
    }
  }
});
