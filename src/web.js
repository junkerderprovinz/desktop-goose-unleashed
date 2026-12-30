// The goose in a browser. She is built from crates/web, and this passes on what happens on the page and does what she asks for.
import init, { Shell } from './wasm/goose.js';
import { mountMenu, mountPanel, mountPicker, picksWord } from './ui/ui.js';
import { book, keep, remember } from './book.js';
import { onDuty } from './duty.js';
import { onWords, t } from './i18n.js';
import { Locked, wish, work } from './socket.js';
import { speaker } from './speaker.js';
import { local, session } from './storage.js';
import { HELPERS, change, direction, nameOf, onChange, onPoke, ownHonks, ownMemes, settings, showTheme, spoken } from './store.js';

// Laid over somebody else's page by overlay.js.
const guest = new URLSearchParams(location.search).has('overlay');
const demo = !('agent' in document.body.dataset);
const page = document.documentElement;
const reach = document.getElementById('reach');
const desktop = document.getElementById('backdrop');
// Memes are shown 420 pixels wide, which this covers on the sharpest screens.
const MEME = 1260;
// How long after a picture did not arrive it is asked for again, in milliseconds.
const AGAIN = 5000;

const between = (lo, hi) => lo + Math.random() * (hi - lo);
const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

// The look of the settings window is loaded into the page, so her own windows keep out of its way.
const shadow = document.getElementById('ui').attachShadow({ mode: 'open' });
shadow.innerHTML = '<link rel="stylesheet" href="style.css"><div id="stage"><section class="panel" hidden></section><div class="menu" hidden></div><section class="picker" hidden></section></div>';
const [panelEl, menuEl, pickerEl] = shadow.getElementById('stage').children;
const panel = mountPanel(panelEl, (act) => (act.act === 'keep' ? change(act.settings) : goose.panel(JSON.stringify(act))), { book });
const menu = mountMenu(menuEl, ({ act }) => {
  menu.show(null);
  goose.menu(act);
});
const picker = mountPicker(pickerEl, ({ helper }) => {
  change({ helper });
  goose.poke('honk');
});

const vocabulary = async (lang) => (await fetch(`words/${lang}.json`)).text();

// The letters of each alphabet come in a file of their own.
async function learn() {
  const words = await vocabulary(spoken());
  await Promise.all(['"IBM Plex Sans Variable"', '"Sedgwick Ave Display"'].map((family) => document.fonts.load(`20px ${family}`, words)));
  return words;
}

const [words] = await Promise.all([learn(), init(), new Promise((resolve) => (shadow.firstChild.onload = resolve))]);

// Two pages would both speak up for the same appointment, so only one looks at the clock and keeps what was said.
let duty = onDuty();
// Any page may be the one where somebody puts her down.
const PLACE = 'goose-place';
const memory = () => Object.fromEntries(['goose-told', 'goose-steps', 'goose-news', 'goose-ideas', PLACE].map((key) => [key, local.getItem(key)]).filter(([, value]) => value));

const opening = {
  width: innerWidth,
  height: innerHeight,
  scale: devicePixelRatio,
  settings,
  words,
  memory: memory(),
  demo,
  seed: Math.random(),
};
const goose = new Shell(document.getElementById('sheet'), JSON.stringify(opening));

const sound = speaker(ownHonks);
sound.hide(document.hidden);
let view = null;
let outline = '';
let grip = [1, 1];
let task = null;
let agendaRead = Promise.resolve();

const pretendWindow = () => (guest ? null : desktop.querySelector('.window:not(.settings)'));

// The wishes that were refused for want of the password, to be made again once there is one.
const refused = new Map();
function lockedOut(error, name, again) {
  if (!(error instanceof Locked)) return;
  refused.set(name, again);
  goose.locked();
}

const deeds = {
  ...sound,
  band: async (tune, from) => {
    const beats = await sound.band(tune, from);
    if (beats) goose.tune(beats);
  },
  change,
  menu({ x, y, name, acts }) {
    menu.show({ view: { name, acts, sound: settings.sound, mode: settings.mode } }).then(() => {
      menuEl.style.left = `${clamp(x, 4, innerWidth - menuEl.offsetWidth - 4)}px`;
      menuEl.style.top = `${clamp(y, 4, innerHeight - menuEl.offsetHeight - 4)}px`;
    });
  },
  noMenu: () => menu.show(null),
  panel(next) {
    view = next;
    panel.show(view && { view, outline, grip });
  },
  openSettings,
  askFront() {
    const r = pretendWindow()?.getBoundingClientRect();
    goose.front(r && [r.left, r.top, r.width, r.height]);
  },
  moveWindow: (x) => (pretendWindow().style.left = `${x}px`),
  haunt() {
    const flights = [...desktop.querySelectorAll('.icon, .window')].map((el, i) => {
      const turn = between(-30, 30);
      const [x, y] = [between(-260, 260), between(-160, 120)];
      const way = [
        { translate: '0 0', rotate: '0deg' },
        { translate: `${x * 0.3}px -90px`, rotate: `${turn}deg`, offset: 0.3 },
        { translate: `${x * 0.7 + 60}px ${y - 140}px`, rotate: `${-turn}deg`, offset: 0.6 },
        { translate: `${x}px ${y}px`, rotate: `${turn / 3}deg` },
      ];
      return el.animate(way, { duration: 3200, delay: i * 160, easing: 'ease-in-out', fill: 'forwards' });
    });
    // The page has to stay usable, so everything drifts back after a while.
    setTimeout(() => flights.forEach((f) => f.reverse()), 25000);
  },
  // One after the other, or an old answer could come in last.
  agenda(from, to) {
    const read = async () => {
      const { calendars } = settings;
      const { timeZone: zone } = Intl.DateTimeFormat().resolvedOptions();
      const asked = { wish: 'agenda', calendars, from, to, zone };
      const got = demo ? null : await wish(asked).catch((e) => lockedOut(e, 'agenda', () => deeds.agenda(from, to)));
      if (got) noteTroubles(calendars, got.troubles);
      const unread = (got?.troubles ?? calendars).map(({ id }) => id);
      goose.agenda(JSON.stringify(got?.events ?? []), JSON.stringify(unread));
    };
    agendaRead = agendaRead.then(read);
  },
  feeds(feeds) {
    if (demo) return;
    const found = wish({ wish: 'news', feeds });
    found.then((got) => {
      goose.feeds(JSON.stringify(got.feeds));
      noteTroubles(feeds, got.troubles);
    }).catch((e) => lockedOut(e, 'feeds', () => deeds.feeds(feeds)));
  },
  reply(id, feed, to, note) {
    const sent = demo ? Promise.resolve() : wish({ wish: 'reply', feed, to, note });
    sent.then(() => goose.replied(id, true), () => goose.replied(id, false));
  },
  ideas(like) {
    if (demo) return;
    const { brains, brain, folder } = settings;
    const found = wish({ wish: 'ideas', brain: brains.find((b) => b.id === brain), folder, like });
    found.then((ideas) => goose.ideas(JSON.stringify(ideas))).catch((e) => lockedOut(e, 'ideas', () => deeds.ideas(like)));
  },
  openLink: (url) => open(url, '_blank', 'noopener'),
  keep: (key, value) => (duty || key === PLACE) && keep(key, value),
  password(text) {
    session.setItem('goose-password', text);
    const again = [...refused.values()];
    refused.clear();
    again.forEach((ask) => ask());
  },
  remember,
  task(id, prompt, pictures, before, files) {
    const { helper, brains, brain, painter, ask, folder, tools } = settings;
    const order = { prompt, pictures, before, files, helper, name: nameOf(), brain: brains.find((b) => b.id === brain), painter, ask, folder, tools };
    task = work(order, (news) => goose.brain(id, JSON.stringify(news)));
  },
  answer: (id, ok, instead) => task.answer(id, ok, instead),
  stopTask: () => task?.stop(),
};

// Which calendars and feeds could not be read the last time. Not every feed is asked each time.
let unread = [];
let showTroubles = () => {};
function noteTroubles(asked, found) {
  unread = [...unread.filter(({ id }) => !asked.some((one) => one.id === id)), ...found];
  showTroubles(unread);
}

async function openSettings() {
  if (document.querySelector('.window.settings')) return;
  const css = document.createElement('link');
  css.rel = 'stylesheet';
  css.href = 'settings/main.css';
  document.head.prepend(css);
  const { mount, troubles } = await import('./settings/settings.js');
  showTroubles = (found) => (troubles.value = found);
  showTroubles(unread);
  const el = document.createElement('div');
  el.className = 'window settings';
  el.innerHTML = '<div class="bar"><span></span><button>×</button></div><div id="settings"></div>';
  const label = () => {
    el.querySelector('span').textContent = t('settings');
    el.querySelector('button').ariaLabel = t('close');
  };
  label();
  const forget = onWords(label);
  desktop.querySelector('.taskbar').before(el);
  const unmount = mount(el.lastChild);
  el.querySelector('button').addEventListener('click', () => {
    unmount();
    forget();
    css.remove();
    el.remove();
    bringMemes();
  });
}

async function shrink(file) {
  const whole = await createImageBitmap(file);
  if (whole.width <= MEME) return whole;
  const small = await createImageBitmap(whole, { resizeWidth: MEME, resizeQuality: 'high' });
  whole.close();
  return small;
}

async function bringMemes() {
  const { helper } = settings;
  if (!helper) return;
  const memes = await Promise.all((await ownMemes(helper)).map((file) => shrink(file).catch(() => null)));
  if (helper === settings.helper) goose.memes(memes.filter(Boolean));
}

async function bringPicture(name) {
  try {
    const file = await fetch(`${name}.webp`);
    goose.picture(name, await createImageBitmap(await file.blob()));
  } catch {
    setTimeout(() => goose.missed(name), AGAIN);
  }
}

let known = {};
async function follow() {
  const was = known;
  known = { lang: spoken(), helper: settings.helper };
  showTheme();
  page.lang = spoken();
  for (const el of [panelEl, menuEl, pickerEl]) el.dir = direction();
  picker.show(settings.helper ? null : { view: { names: Object.fromEntries(HELPERS.map((helper) => [helper, nameOf(helper)])) } });
  goose.settings(JSON.stringify(settings));
  if (known.helper !== was.helper) bringMemes();
  if (known.lang === (was.lang ?? known.lang)) return;
  const { lang } = known;
  const text = await vocabulary(lang);
  if (lang === spoken()) goose.words(text);
}
onChange(follow);
onPoke((what) => (what === 'honks' ? sound.hush() : goose.poke(what)));

let over = null;
let cursor = '';
addEventListener('pointermove', (e) => {
  if (e.target !== over) {
    over = e.target;
    ({ cursor } = getComputedStyle(over));
  }
  goose.pointer(e.clientX, e.clientY, over === reach ? reach.style.cursor : cursor);
}, true);

let holding = false;

function press(x, y) {
  menu.show(null);
  holding = true;
  goose.press(x, y);
}

function release(x, y) {
  if (holding) goose.release(x, y);
  holding = false;
}

// Whoever clicks elsewhere is done with the menu, and buys back a stolen pointer.
function elsewhere(x, y) {
  menu.show(null);
  if (!goose.robbed()) return;
  goose.press(x, y);
  goose.release(x, y);
}

addEventListener('pointerdown', (e) => {
  const target = e.composedPath()[0];
  if (target !== reach && !menuEl.contains(target)) elsewhere(e.clientX, e.clientY);
}, true);
reach.addEventListener('pointerdown', (e) => {
  if (e.button !== 0) return;
  reach.setPointerCapture(e.pointerId);
  press(e.clientX, e.clientY);
});
for (const type of ['pointerup', 'pointercancel']) reach.addEventListener(type, (e) => release(e.clientX, e.clientY));
reach.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  goose.rightClick(e.clientX, e.clientY);
});
addEventListener('keydown', (e) => {
  if (e.key !== 'Escape' || e.defaultPrevented || picksWord(e)) return;
  if (!menuEl.hidden) return void menu.show(null);
  if (!document.querySelector('.window.settings') || panelEl.contains(e.composedPath()[0])) goose.escape();
});
for (const type of ['pointerdown', 'pointerup', 'keydown']) addEventListener(type, sound.wake, true);

const tell = (message) => parent.postMessage(message, '*');
const windows = () => [...[panelEl, menuEl, pickerEl].filter((el) => !el.hidden), ...document.querySelectorAll('.window.settings')];

// While somebody pulls at a corner the pointer may be anywhere.
let pulling = false;
for (const type of ['pointerdown', 'pointerup', 'pointercancel']) {
  panelEl.addEventListener(type, (e) => (pulling = type === 'pointerdown' && Boolean(e.composedPath()[0].closest('.grip'))), true);
}

let told = '';
let toldAt = 0;
let opened = 0;
// Whether the last pointer was a finger, or on a phone the first one will be.
let finger = matchMedia('(pointer: coarse)').matches;
// A finger is nowhere between two taps. While this is set the page takes it to be over the window
// that is open, so the frame has the next tap from the start.
let resting = false;

function rest() {
  resting = true;
  told = '';
}

// What overlay.js sees of the pointer. `hers` says that it caught it over one of her boxes, before the frame could.
// Any script on the page can send this, so it may move the goose but never press a button.
function hear({ type, x, y, cursor, hers, touch }) {
  const ends = type === 'pointerup' || type === 'pointercancel';
  if (type !== 'contextmenu') {
    finger = touch;
    resting = false;
  }
  goose.pointer(x, y, cursor);
  if (!hers) return type === 'pointerdown' && elsewhere(x, y);
  if (ends && touch) rest();
  if (ends) return release(x, y);
  if (document.elementFromPoint(x, y) !== reach) return;
  if (type === 'pointerdown') press(x, y);
  if (type === 'contextmenu') goose.rightClick(x, y);
}

if (guest) {
  // WebKit hands a touch to the frame even while the page lets everything through it,
  // and drops the click unless the page hears of the touch.
  for (const type of ['pointermove', 'pointerdown', 'dragover']) {
    addEventListener(type, (e) => {
      finger = e.pointerType === 'touch';
      resting = false;
      tell({ at: { x: e.clientX, y: e.clientY } });
    });
  }
  for (const type of ['pointerup', 'pointercancel']) {
    addEventListener(type, (e) => {
      const [el] = e.composedPath();
      if (finger && (el === reach || windows().some((w) => w.contains(el)))) rest();
    }, true);
  }
  addEventListener('message', ({ source, data }) => source === parent && hear(data));
}

// The page around the frame has to know where to let her have the pointer.
function tellHits(now, boxes) {
  if (now - toldAt < 33) return;
  const places = windows().map((el) => el.getBoundingClientRect());
  if (finger && places.length > opened) resting = true;
  opened = places.length;
  const everything = holding || pulling || document.querySelector('.window.settings');
  const all = everything ? [[0, 0, innerWidth, innerHeight]] : [...boxes, ...places.map((r) => [r.x, r.y, r.width, r.height])];
  const hits = all.map((box) => box.map(Math.round)).map(([x, y, w, h]) => ({ x, y, w, h }));
  const news = { hits, robbed: goose.robbed(), scheme: getComputedStyle(page).colorScheme };
  if (resting) {
    const [r] = places;
    news.at = r ? { x: r.x + r.width / 2, y: r.y + r.height / 2 } : {};
    resting = Boolean(r);
  }
  const json = JSON.stringify(news);
  if (json === told) return;
  told = json;
  toldAt = now;
  tell(news);
}

new ResizeObserver(() => panelEl.hidden || goose.panelSize(panelEl.offsetWidth, panelEl.offsetHeight)).observe(panelEl);

function placePanel() {
  const seat = view && goose.seat();
  // Something invisible could not take the focus.
  panelEl.style.opacity = seat ? 1 : 0;
  if (!seat) return;
  const [x, y, path, ...pull] = seat;
  panelEl.style.transform = `translate(${x}px, ${y}px)`;
  if (path === outline && String(pull) === String(grip)) return;
  [outline, grip] = [path, pull];
  panel.show({ view, outline, grip });
}

function pass(ms) {
  const news = goose.step(ms, sound.second());
  if (news) for (const [deed, ...what] of JSON.parse(news)) deeds[deed](...what);
}

let last = performance.now();
function tick(now) {
  // First of all, so that nothing that goes wrong below stops her for good.
  requestAnimationFrame(tick);
  pass(clamp(now - last, 0, 50));
  last = now;
  goose.draw().forEach(bringPicture);
  const sway = goose.sway();
  desktop.style.transform = sway ? `matrix(${sway})` : '';
  placePanel();
  const numbers = [...goose.reach()];
  const boxes = Array.from({ length: numbers.length / 4 }, (_, i) => numbers.slice(4 * i, 4 * i + 4));
  reach.style.clipPath = `path("M0 0${boxes.map(([x, y, w, h]) => `M${x} ${y}h${w}v${h}h${-w}Z`).join('')}")`;
  reach.style.cursor = goose.cursor();
  page.classList.toggle('robbed', goose.robbed());
  if (guest) tellHits(now, boxes);
}

const calm = matchMedia('(prefers-reduced-motion: reduce)');
calm.addEventListener('change', () => goose.calm(calm.matches));
goose.calm(calm.matches);
const dark = matchMedia('(prefers-color-scheme: dark)');
dark.addEventListener('change', () => goose.dark(dark.matches));
goose.dark(dark.matches);
addEventListener('resize', () => goose.resize(innerWidth, innerHeight, devicePixelRatio));
document.addEventListener('visibilitychange', () => {
  sound.hide(document.hidden);
  if (!document.hidden) bringMemes();
});
document.fonts.addEventListener('loadingdone', () => goose.fonts());
// Out of sight she stands still, but a reminder comes through all the same.
setInterval(() => {
  const was = duty;
  duty = onDuty();
  if (duty && !was) goose.recall(JSON.stringify(memory()));
  goose.clock(duty);
  if (document.hidden) pass(0);
}, 1000);

document.body.classList.add('web');
document.body.classList.toggle('guest', guest);
follow();
if (location.hash === '#settings') openSettings();
requestAnimationFrame(tick);
