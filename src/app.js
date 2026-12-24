// A goose, or a ghost, that walks over the desktop and hands tasks to an agent.
import { letters, t } from './i18n.js';
import { Locked, agent, describe } from './agent.js';
import { BRAIN_NAMES } from './brain/catalog.js';
import { clock, today } from './clock.js';
import * as sound from './sound.js';
import { PRANKS_OF, WILD_OF, change, direction, nameOf, onChange, onPoke, ownMemes, settings, showTheme, spoken } from './store.js';
import { ARROW, CHART, EGG, HAND, IBEAM, SHADES, STICK, footprint } from './things.js';
import { nonsense } from './nonsense.js';
import { toys } from './toys.js';
import { wild as steroids } from './wild.js';
import { party } from './party.js';

const desktop = Boolean(window.__TAURI__);
const invoke = desktop ? window.__TAURI__.core.invoke : () => {};
// Laid over somebody else's page by overlay.js.
const guest = new URLSearchParams(location.search).has('overlay');
showTheme();
document.body.classList.add(desktop ? 'desktop' : 'web');
document.body.classList.toggle('guest', guest);

const CHARACTERS = {
  goose: { w: 138, h: 150, shouts: 'honks' },
  booh: { w: 80, h: 112, shouts: 'boos' },
};
const gooseEl = document.getElementById('goose');
const panel = document.getElementById('panel');
const menu = document.getElementById('menu');
const picker = document.getElementById('picker');
const bubble = document.getElementById('bubble');
const stage = document.getElementById('stage');
// The upper half of the beak once more, drawn over whatever she holds.
const jaw = document.createElement('div');
jaw.className = 'sprite jaw';
jaw.hidden = true;
gooseEl.after(jaw);
const GHOST = ['idle', 'back', 'wave', 'blink', 'boo', 'fly1', 'fly2', 'carry', 'angry', 'giggle', 'held1', 'held2', 'knock1', 'knock2', 'armour', 'charge', 'front', 'side', 'rear'];
const ART = {
  goose: '<div class="sprite"></div>',
  booh: `<div class="ghost">${GHOST.map((pose) => `<img class="${pose}" src="booh/${pose === 'wave' ? 'waving' : pose}.webp" alt="">`).join('')}</div>`,
};

let who = null;
let GW = 138;
let GH = 150;
let art = null;
const g = { who: null, x: 140, y: innerHeight - 220, dir: 1, heading: 0, target: null, pause: 1500, act: '', since: 0, walked: 0, size: 1, col: 0, row: 2 };

function setCharacter(name) {
  who = g.who = name;
  ({ w: GW, h: GH } = CHARACTERS[name]);
  gooseEl.className = `goose ${name} ${g.act}`;
  gooseEl.style.width = `${GW}px`;
  gooseEl.style.height = `${GH}px`;
  gooseEl.innerHTML = ART[name];
  gooseEl.hidden = false;
  art = gooseEl.firstElementChild;
}

function showPicker() {
  menu.hidden = true;
  picker.innerHTML =
    `<h2>${t('pickTitle')}</h2><div class="tiles">` +
    `<button data-c="goose"><span class="art">${ART.goose}</span>${esc(nameOf('goose'))}</button>` +
    `<button data-c="booh"><span class="art"><img src="booh/idle.webp" alt=""></span>${esc(nameOf('booh'))}</button>` +
    `</div><p>${t('pickHint')}</p>`;
  picker.hidden = false;
}

picker.addEventListener('click', (e) => {
  const b = e.target.closest('[data-c]');
  if (!b) return;
  change({ helper: b.dataset.c });
  honk();
});
let open = false;
let task = null;
let session = null;
let drag = null;
let actTimer = 0;

function setAct(act, ms) {
  if (g.act !== act) {
    gooseEl.classList.remove(g.act || 'none');
    gooseEl.classList.add(act);
    g.act = act;
    g.since = performance.now();
  }
  clearTimeout(actTimer);
  if (ms) actTimer = setTimeout(() => setAct('idle'), ms);
}

function fill(el, text) {
  el.innerHTML = '<svg><path/></svg><span></span>';
  el.lastChild.textContent = text;
}

let shoutTimer = 0;
function shout(text, { ms = 1000, answers = null, voice = true } = {}) {
  clearTimeout(shoutTimer);
  if (voice) speak();
  fill(bubble, text);
  if (answers) {
    const row = document.createElement('div');
    row.className = 'answers';
    for (const [label, then] of answers) {
      const b = document.createElement('button');
      b.textContent = label;
      b.addEventListener('click', then);
      row.append(b);
    }
    bubble.append(row);
  } else shoutTimer = setTimeout(hush, ms);
  // The reflow restarts the pop when one shout follows another.
  bubble.hidden = true;
  bubble.offsetWidth;
  bubble.hidden = false;
}

function hush() {
  bubble.hidden = true;
}

const TAIL = 16;

// Outline of a w by h bubble whose tail leaves the given side at tip, measured along that side.
function outline(w, h, side, tip) {
  const length = side === 'bottom' ? w : h;
  const c = Math.min(22, length * 0.3);
  const half = Math.min(12, length / 2 - c);
  const edges = {
    top: [[c, 0], [w - c, 0], [0, -1]],
    right: [[w, c], [w, h - c], [1, 0]],
    bottom: [[w - c, h], [c, h], [0, 1]],
    left: [[0, h - c], [0, c], [-1, 0]],
  };
  const corners = [[w, 0], [w, h], [0, h], [0, 0]];
  let d = `M${edges.top[0]}`;
  Object.entries(edges).forEach(([name, [a, b, [nx, ny]]], i) => {
    if (name === side) {
      const way = Math.sign(b[0] - a[0] + b[1] - a[1]);
      const at = (along, out) => (nx ? [a[0] + nx * out, along] : [along, a[1] + ny * out]);
      const root = clamp(tip, c + half, length - c - half);
      const [from, to] = [at(root - half * way, 0), at(root + half * way, 0)];
      const apex = at(clamp(tip, 6, length - 6), TAIL);
      d += `L${from}Q${at(root - 5 * way, 5)} ${apex}Q${at(root + 5 * way, 5)} ${to}`;
    }
    d += `L${b}Q${corners[i]} ${Object.values(edges)[(i + 1) % 4][0]}`;
  });
  return `${d}Z`;
}

// Puts a bubble above the head, or beside it where there is no room, with the tail at the mouth.
function seat(el, b = g) {
  const { w: bw, h: bh } = CHARACTERS[b.who];
  const w = el.offsetWidth;
  const h = el.offsetHeight;
  const gap = TAIL + 2;
  const peeks = b === g && errand?.peek;
  // She grows from her feet, so the head and the beak move away from that point as she gets bigger.
  // Sir Booh's picture has room above the halo, and that room grows with him.
  const foot = artLeft(b) + bw * 0.42;
  const top = b.y + bh - (bh - 4) * b.size + (b.who === 'booh' ? 44 * (b.size - 1) : 0);
  const mouth = foot + (b.x + (b.who === 'goose' ? (b.dir > 0 ? 100 : 16) : bw / 2 + b.dir * 14) - foot) * b.size;
  const [left, right] = [foot - bw * 0.42 * b.size - gap, foot + bw * 0.58 * b.size + gap];
  const fits = { bottom: top - gap - h >= 8 && !b.hanging, left: right + w <= innerWidth - 8, right: left - w >= 8 };
  const [front, back] = b.dir > 0 ? ['left', 'right'] : ['right', 'left'];
  const level = b.y + bh - bh * (b.hanging ? -0.7 : peeks ? 0.58 : 0.7) * b.size;
  const side = (peeks === 'side' ? [front] : ['bottom', front, back]).find((s) => fits[s]) ?? 'bottom';
  let x = side === 'left' ? right : left - w;
  let y = clamp(level - h * 0.35, 8, Math.max(8, innerHeight - h - 8));
  if (side === 'bottom') {
    x = clamp(mouth - (b.dir > 0 ? 44 : w - 44), 8, Math.max(8, innerWidth - w - 8));
    y = Math.max(8, top - gap - h);
  }
  el.style.transform = `translate(${x}px, ${y}px)`;
  const tip = side === 'bottom' ? mouth - x : level - y;
  el.querySelector('path').setAttribute('d', outline(w, h, side, tip));
  return side;
}

function honk() {
  setAct('honk', 450);
  if (bubble.hidden && !open) shout(deal(CHARACTERS[who].shouts), { voice: false });
  if (who === 'goose') sound.honk();
  else sound.boo();
}

// Nothing gets said without a sound: a honk from the goose, a hoot from Sir Booh.
function speak() {
  if (g.act === 'idle') setAct('honk', 450);
  if (who === 'goose') sound.honk();
  else sound.hoot();
}

function startle() {
  honk();
  if (matchMedia('(prefers-reduced-motion: reduce)').matches) return;
  gooseEl.animate({ translate: ['0 0', '0 -16px', '0 0'] }, { duration: 280, easing: 'ease-out' });
}

function randomSpot() {
  const hideout = TOYS.hideout();
  if (hideout) return hideout;
  const bottom = desktop || guest ? 30 : 90;
  return {
    x: 20 + Math.random() * (innerWidth - GW - 40),
    y: 60 + Math.random() * (innerHeight - GH - 60 - bottom),
  };
}

function arrive() {
  setAct('idle');
  if (open) return;
  if (errand) return errand.next();
  if (quiet()) {
    g.dir = -1;
    g.pause = (20000 + Math.random() * 40000) * { rare: 2.5, normal: 1, often: 0.4 }[settings.rate];
    return;
  }
  if (rampage) return rampage.charging ? strike() : charge();
  const { pranks } = settings;
  if (wild() && pranks.chase && Math.random() < 0.5) return startRampage();
  g.pause = ((1500 + Math.random() * 4000) / (wild() ? 4 : 1)) * { rare: 2.5, normal: 1, often: 0.4 }[settings.rate];
  if (Math.random() < 0.65) PRANKS[nextPrank()]?.();
}

// Every allowed prank comes up once before any of them comes back, the everyday ones twice.
const EVERYDAY = ['shout', 'peck', 'note', 'meme'];
let program = [];
let lastPrank = '';
function nextPrank() {
  const allowed = [...PRANKS_OF[who], ...(wild() ? WILD_OF[who] : [])].filter((id) => settings.pranks[id] && PRANKS[id]);
  program = program.filter((id) => allowed.includes(id));
  if (!program.length) program = shuffle(allowed.flatMap((id) => (EVERYDAY.includes(id) ? [id, id] : [id])));
  const i = Math.max(0, program.findIndex((id) => id !== lastPrank));
  [lastPrank] = program.splice(i, 1);
  return lastPrank;
}

function speed() {
  if (open || quiet()) return 170;
  if (rampage) return 480;
  if (errand?.chasing) return 320;
  if (errand?.pace) return errand.pace;
  // Every step backwards is a tug.
  if (errand?.backwards) return (wild() ? 190 : 95) * (0.4 + 1.2 * Math.sin((g.walked / STRIDE) * Math.PI * 2) ** 2);
  return wild() ? 200 : 75;
}

function move(dt) {
  if (rampage?.charging) aim();
  if (errand?.chasing) stalk();
  if (g.target) {
    const dx = g.target.x - g.x;
    const dy = g.target.y - g.y;
    const d = Math.hypot(dx, dy);
    if (d < 2) {
      g.target = null;
      arrive();
      return;
    }
    // Sir Booh glides to a halt instead of stopping dead.
    const brake = who === 'booh' && !rampage ? clamp(d / 110, 0.22, 1) : 1;
    const s = Math.min(d, speed() * brake * dt);
    g.x += (dx / d) * s;
    g.y += (dy / d) * s;
    const way = errand?.backwards ? -1 : 1;
    g.walked += s * way;
    g.heading = Math.atan2(dy, dx);
    if (Math.abs(dx) > 1 && !errand?.peek && !errand?.steady) g.dir = Math.sign(dx) * way;
    setAct('walk');
    return;
  }
  if (open || rampage || errand || !bubble.hidden) return;
  g.pause -= dt * 1000;
  if (!quiet()) {
    if (g.pause <= 0) g.target = randomSpot();
    return;
  }
  // In quiet mode the corner is home, and only the pranks switched back on get out of it.
  const home = corner();
  if (Math.hypot(home.x - g.x, home.y - g.y) > 4) g.target = home;
  else if (g.pause <= 0) {
    g.pause = 20000;
    PRANKS[nextPrank()]?.();
  }
}

const clamp = (v, lo, hi) => Math.max(lo, Math.min(hi, v));

// Sprite rows: walking, walking with something in the beak, single poses, walking with the knife,
// curled up, in flight, sitting down to sleep and shaking out her feathers.
const POSE = { idle: 0, blink: 1, honk: 2, peckDown: 3, peckGround: 4, hiss: 5, strain: 7 };
// Pixels covered by one full walk cycle, so the feet do not slide.
const STRIDE = 55;

const beat = (now, ms) => Math.floor(now / ms) % 2;

// The tantrum in 40 pictures from the sixth row on: head back, out with the honk, and back to standing.
function tween(first, count, part) {
  const i = first + Math.min(count - 1, Math.floor(part * count));
  return [i & 7, 5 + (i >> 3)];
}

function frame(now) {
  const age = now - g.since;
  if (g.act === 'carried') return [POSE.hiss + beat(now, 160), 2];
  if (errand?.peek === 'side') return [0, 1];
  if (errand?.peek) return [g.act === 'honk' ? POSE.honk : POSE.idle, 2];
  const row = rampage || errand?.knife ? 3 : errand?.held || errand?.pointer || errand?.shoving ? 1 : 0;
  // At full charge the true stride would flicker, so the legs take longer steps.
  if (g.act === 'walk') return [Math.floor((g.walked / (rampage ? STRIDE * 2.5 : STRIDE)) * 8) & 7, row];
  if (g.act === 'reach') return [age < 90 || age > 390 ? POSE.peckDown : POSE.peckGround, 2];
  // The beak stays open until it shuts on the pointer.
  if (g.act === 'snap') return [age < SNAP_MS ? POSE.honk : POSE.peckDown, 2];
  if (rampage) return [2, row];
  if (row) return [0, row];
  if (g.act === 'sleep') return [3, 4];
  if (g.act === 'shake') return [4, 4];
  if (g.act === 'lay') return [POSE.strain, 2];
  if (g.act === 'honk') return [POSE.honk, 2];
  if (g.act === 'inhale') return tween(0, 24, age / 1150);
  if (g.act === 'bellow') return tween(24, 6, age / 200);
  if (g.act === 'unwind') return tween(30, 10, age / 500);
  if (g.act === 'peck') return [age < 150 || age > 1150 || (age > 550 && age < 700) ? POSE.peckDown : POSE.peckGround, 2];
  return [now % 3700 < 140 ? POSE.blink : POSE.idle, 2];
}

// Walking mostly up or down the screen, she shows her front or her back.
function facing() {
  if (g.approaching) return g.approaching;
  if (g.act !== 'walk' || (who === 'goose' && g.row !== 0) || g.hanging || rampage) return null;
  const down = Math.sin(g.heading);
  return down > 0.82 ? 'toward' : down < -0.82 ? 'away' : null;
}

// Sir Booh from all sides, starting at the front. Past his back the pictures come mirrored.
const SIDES = ['front', 'idle', 'side', 'rear', 'back', 'rear', 'side', 'idle'];
function turned(turns) {
  const side = Math.round((turns - Math.floor(turns)) * SIDES.length) % SIDES.length;
  return { pose: SIDES[side], dir: side > 4 ? -1 : 1 };
}

// Two turns on the spot, from the picture he stands in back to it.
function pirouette(now) {
  if (who !== 'booh' || g.act !== 'peck') return null;
  const k = clamp(((now - g.since) / 1600 - 0.12) / 0.7, 0, 1);
  return turned(1 / SIDES.length + 2 * k * k * (3 - 2 * k));
}

function ghostPose(now) {
  if (g.pose) return g.pose;
  if (g.knocking) return gooseEl.classList.contains('knocking') ? 'knock2' : 'knock1';
  if (g.armoured) return g.act === 'walk' ? 'charge' : 'armour';
  if (g.act === 'carried') return `held${1 + beat(now, 180)}`;
  if (errand?.peek) return g.act === 'honk' ? 'wave' : 'idle';
  if (errand?.waiting && g.act !== 'walk') return now % 4200 < 2700 ? 'wave' : 'idle';
  if (errand?.held) return 'carry';
  const talking = sound.mouth();
  if (talking) return { boo: 'boo', laugh: 'giggle', talk: beat(now, 160) ? 'boo' : 'idle' }[talking];
  if (rampage) return 'angry';
  const turn = facing();
  if (turn) return turn === 'away' ? 'back' : 'idle';
  if (g.act === 'walk') return `fly${1 + beat(now, 220)}`;
  const pose = { honk: 'boo', ask: 'wave', giggle: 'giggle' }[g.act];
  return pose ?? (now % 4300 < 150 ? 'blink' : 'idle');
}

// The new picture fades in over the old one, which only goes once it is covered, so he never turns see-through.
function showPose(ghost, pose, cut = g.act === 'dance' || g.act === 'peck') {
  const was = ghost.dataset.pose ?? 'idle';
  if (was === pose) return;
  ghost.dataset.pose = pose;
  clearTimeout(ghost.fade);
  const flapping = (was.startsWith('fly') && pose.startsWith('fly')) || sound.mouth() === 'talk';
  // In armour the lance sits elsewhere in every picture, so a fade would show two of them.
  const swap = cut || [was, pose].some((p) => p === 'armour' || p === 'charge');
  const ms = swap ? 0 : was.startsWith('knock') && pose.startsWith('knock') ? 40 : flapping ? 110 : 320;
  for (const img of ghost.children) {
    if (img.matches('.hat')) continue;
    const role = img.className === pose ? 'in' : img.className === was && !swap ? 'out' : 'off';
    img.style.zIndex = { in: 2, out: 1, off: 0 }[role];
    img.style.transition = role === 'in' && ms ? `opacity ${ms}ms ease-out` : 'none';
    if (role !== 'out') img.style.opacity = role === 'in' ? 1 : 0;
  }
  ghost.fade = setTimeout(() => {
    for (const img of ghost.children) if (img.className !== pose && !img.matches('.hat')) img.style.opacity = 0;
  }, ms);
}

// On steroids: back off to the far corner, then charge at the mouse pointer.
const CHARGE_MS = 15000;
const wild = () => settings.mode === 'steroids';
const quiet = () => settings.mode === 'quiet';
let rampage = null;
const pointer = { x: innerWidth / 2, y: innerHeight / 2 };
document.addEventListener('pointermove', (e) => Object.assign(pointer, { x: e.clientX, y: e.clientY }));
const windows = [panel, menu, picker];
let finger = matchMedia('(pointer: coarse)').matches;
if (guest) {
  // WebKit hands a touch to the frame even while the page lets everything through it,
  // and drops the click unless the page hears of the touch.
  for (const type of ['pointermove', 'pointerdown']) {
    addEventListener(type, (e) => {
      finger = e.pointerType === 'touch' && windows.some((el) => el.contains(e.target));
      parent.postMessage({ x: e.clientX, y: e.clientY }, '*');
    });
  }
  addEventListener('message', ({ source, data }) => {
    if (source !== parent) return;
    Object.assign(pointer, { x: data.x, y: data.y });
    finger = Boolean(data.tap);
    if (!data.tap) return;
    const el = document.elementFromPoint(data.x, data.y);
    if (gooseEl.contains(el)) greet();
    // The page around her can make a tap up, so it reaches her toys and never a window with something to decide.
    else if (el?.closest('.thing, .scrap, .egg, .lamp, .answers')) el.click();
  });
}
const pick = (list) => list[Math.floor(Math.random() * list.length)];
const shuffle = (list) => list.map((item) => [Math.random(), item]).sort((a, b) => a[0] - b[0]).map(([, item]) => item);

// Deals one of the texts under a key, and repeats none before all of them were used.
let hands = {};
function deal(key) {
  if (!hands[key]?.length) hands[key] = shuffle(t(key));
  return hands[key].pop();
}

// The stage itself never turns around: everything on it is placed from the left.
function showLanguage() {
  if (document.documentElement.lang !== spoken()) hands = {};
  document.documentElement.lang = spoken();
  for (const el of windows) el.dir = direction();
}
showLanguage();

function startRampage() {
  if (rampage || errand || open) return;
  rampage = { charging: false };
  g.target = {
    x: pointer.x < innerWidth / 2 ? innerWidth - GW - 30 : 30,
    y: pointer.y < innerHeight / 2 ? innerHeight - GH - 90 : 60,
  };
}

function charge() {
  g.dir = Math.sign(pointer.x - g.x) || 1;
  shout(deal(who === 'goose' ? 'threats' : 'threatsBooh'), { ms: 2600 });
  if (who === 'goose') sound.play('knife');
  const mine = rampage;
  setTimeout(() => {
    if (rampage !== mine) return;
    rampage.charging = true;
    rampage.until = performance.now() + CHARGE_MS;
    sound.play(who === 'goose' ? 'wings' : 'gust');
  }, 1500);
}

// Catching up with the pointer earns it a bite, and the hunt goes on until time is up.
function aim() {
  const now = performance.now();
  if (now > rampage.until) return strike();
  g.target = { x: clamp(pointer.x - GW / 2, 0, innerWidth - GW), y: clamp(pointer.y - GH / 2, 0, innerHeight - GH) };
  if (Math.hypot(g.target.x - g.x, g.target.y - g.y) < 90 && now - (rampage.bit ?? 0) > 1400) {
    rampage.bit = now;
    if (who === 'goose') sound.play('snap');
    else sound.play('cackle', 0.6);
  }
  locatePointer();
}

// The page sees no pointer events while clicks pass through the window.
async function locatePointer() {
  if (!desktop) return;
  const p = await window.__TAURI__.window.cursorPosition();
  Object.assign(pointer, { x: p.x / devicePixelRatio, y: p.y / devicePixelRatio });
}

function strike() {
  stopRampage();
  if (who === 'goose') {
    setAct('honk', 900);
    sound.honk();
    shout(deal('punchlines'), { ms: 2400 });
  } else {
    scare();
  }
  g.pause = 4000;
}

function scare() {
  setAct('honk', 1600);
  g.size = 2.8;
  setTimeout(() => (g.size = 1), 1500);
  sound.boo(true);
  shout(t('bigBoo'), { ms: 1600 });
}

function stopRampage() {
  rampage = null;
  g.target = null;
}

function dropEverything() {
  const { abort } = errand ?? {};
  errand = null;
  abort?.();
  if (rampage) stopRampage();
}

// In quiet mode the helper waits in the corner above the taskbar.
const corner = () => ({ x: innerWidth - GW - 24, y: innerHeight - GH - (desktop ? 56 : 52) });

let mode = settings.mode;
function follow() {
  showTheme();
  showLanguage();
  picker.hidden = Boolean(settings.helper);
  if (settings.helper && settings.helper !== who) {
    dropEverything();
    sound.loop('wind', 0, 0.5);
    setCharacter(settings.helper);
  }
  if (settings.mode === mode) return;
  mode = settings.mode;
  dropEverything();
  g.target = null;
  g.pause = 300;
  if (quiet() && !open) g.target = corner();
  if (wild() && settings.pranks.chase) startRampage();
}
onChange(follow);

// Nothing of hers shows while a film or a game fills the screen.
let gone = false;
async function makeRoom() {
  const full = settings.fullscreen && Boolean(await invoke('full_screen'));
  if (full === gone) return;
  gone = full;
  if (gone) dropEverything();
  sound.mute(gone);
  document.body.classList.toggle('gone', gone);
  invoke('step_aside', { aside: gone });
}
if (desktop) setInterval(makeRoom, 1000);

// The system has the last word, because somebody may have thrown her out of its own list.
async function keepAutostart() {
  let now = await invoke('autostart_get');
  change({ autostart: now });
  onChange(async () => {
    if (settings.autostart === now) return;
    now = settings.autostart;
    await invoke('autostart_set', { on: now }).catch(() => change({ autostart: !now }));
  });
}
if (desktop) keepAutostart();

// The helper walks to the middle of the screen and stays until somebody answers.
function insist(text, answers) {
  dropEverything();
  g.target = { x: clamp(innerWidth / 2 - GW / 2, 20, innerWidth - GW - 20), y: innerHeight * 0.62 };
  const leave = (reply) => {
    errand = null;
    hush();
    if (reply) shout(reply, { ms: 1800 });
    g.target = quiet() ? corner() : null;
  };
  // Once in the middle she honks, and Sir Booh waves until somebody answers.
  errand = { waiting: true, next: () => setAct('honk', 2600) };
  sound.play('horn');
  shout(text, { voice: false, answers: answers.map(([label, reply, then]) => [label, () => (leave(reply), then?.())]) });
}

function remind(title, start) {
  if (!who || open || gone) return void setTimeout(() => remind(title, start), 60_000);
  const min = Math.ceil((start - Date.now()) / 60_000);
  const what = title || t('untitled');
  const nag = () => settings.stubborn && setTimeout(() => remind(title, start), 5 * 60_000);
  insist(t(min > 1 ? 'reminder' : min === 1 ? 'reminderSoon' : 'reminderNow', { min, what }), [
    [t('coming')],
    [t('later'), settings.stubborn ? t('nag') : '', nag],
  ]);
}

const time = (ms) => new Date(ms).toLocaleTimeString(spoken(), { hour: '2-digit', minute: '2-digit' });

function bringPlan(events) {
  const [from, to] = today();
  const lines = events
    .filter((e) => e.start < to && e.end > from)
    .map((e) => `<li>${e.allDay ? '' : `<b>${time(e.start)}</b> `}${esc(e.title || t('untitled'))}</li>`);
  const plan = lines.length ? `<h3>${t('plan')}</h3><ul>${lines.join('')}</ul>` : `<p>${t('noPlan')}</p>`;
  dropEverything();
  fetchFromOutside(() => litter('scrap note', plan), { urgent: true });
}

// A new version lies in place and only waits for a restart.
function molt() {
  if (!who || busy() || gone || drag) return void setTimeout(molt, 60_000);
  insist(t('molted'), [[t('restart'), '', () => invoke('update_restart')], [t('later')]]);
}

const TELL = {
  event: ({ title, minutes }) => remind(title, Date.now() + minutes * 60_000),
  digest: (_, events) => bringPlan(events),
  home: () => insist(deal('homeLines'), [[t('going')], [t('later'), t('nag')]]),
  water: () => shout(deal('waterLines'), { ms: 5000 }),
  breaks: () => shout(deal('breakLines'), { ms: 5000 }),
};

onPoke((what) => {
  if (!who || open) return;
  if (what === 'remind') remind(t('demoEvent'), Date.now() + settings.lead * 60_000);
  if (what === 'honk') honk();
  const prank = PRANKS[what.split('prank:')[1]];
  if (!prank) return;
  dropEverything();
  g.target = null;
  prank();
});

// What the goose is up to: next runs when she arrives, abort when something interrupts her.
let errand = null;
const busy = () => errand || rampage || open;

const PRANKS = {
  shout: honk,
  peck,
  note: () => fetchFromOutside(makeNote),
  meme: () => fetchFromOutside(makeMeme),
  peek,
  mud: stepInMud,
  egg: layEgg,
  mouse: stealPointer,
  windows: pushWindow,
  fetch: () => stage.querySelector('.thing.stick') || fetchFromOutside(makeStick),
};

function peck() {
  const ms = who === 'goose' ? 1300 : 1600;
  setAct('peck', ms);
  g.pause = Math.max(g.pause, ms);
  if (who === 'booh') sound.play('whoosh');
}

const nearSide = () => (g.x + GW / 2 < innerWidth / 2 ? -1 : 1);
const beyond = (side) => ({ x: side < 0 ? -GW - 20 : innerWidth + 20, y: clamp(g.y, 120, innerHeight - GH - 120) });

function wayBackIn(side) {
  const way = innerWidth * (0.2 + Math.random() * 0.35);
  return {
    x: side < 0 ? way : innerWidth - GW - way,
    y: clamp(g.y + Math.random() * 160 - 80, 60, innerHeight - GH - 120),
  };
}

const MAX_SCRAPS = 5;
const cluttered = () => stage.querySelectorAll('.scrap').length >= MAX_SCRAPS;

function fetchFromOutside(make, { urgent = false } = {}) {
  if (busy() || (cluttered() && !urgent)) return;
  const side = nearSide();
  g.target = beyond(side);
  errand = {
    async next() {
      const mine = errand;
      const el = await make();
      if (errand !== mine) return;
      take(el);
      errand = { held: el, next: letGo, abort: () => putDown(el) };
      sound.play(who === 'booh' ? 'whoosh' : el.matches('.stick') ? 'peck' : 'paper', who === 'booh' ? 0.5 : 1);
      g.target = wayBackIn(side);
      if (el.matches('.scrap')) pullIn(el, side);
    },
  };
}

// Paper is too big to carry, so she walks backwards and pulls it in by its edge.
function pullIn(el, side) {
  const [w, h] = [el.offsetWidth, el.offsetHeight];
  const above = h * PINCH - 75;
  const level = (y) => clamp(y, above + 12, Math.max(above + 12, innerHeight - 60 - h + above));
  const further = Math.random() * innerWidth * 0.25;
  errand.backwards = true;
  g.y = level(g.y);
  g.target = {
    x: side < 0 ? Math.min(w + 20 + further, innerWidth - GW) : Math.max(innerWidth - w - GW - further, 0),
    y: level(g.y + Math.random() * 80 - 40),
  };
}

function thing(kind, html) {
  const el = document.createElement('article');
  el.className = `thing ${kind}`;
  el.innerHTML = html;
  return el;
}

// A thing that stays until somebody takes it away.
function litter(kind, html) {
  const el = thing(kind, `<button aria-label="${t('close')}">×</button>${html}`);
  el.firstChild.addEventListener('click', (e) => {
    e.stopPropagation();
    if (el === errand?.held || el.matches('.stick')) dropEverything();
    el.remove();
  });
  return el;
}

const lyingAround = () => [...stage.querySelectorAll('.thing:not(.pointer)')].filter((el) => el !== errand?.held);

function tidyUp() {
  lyingAround().forEach((el) => el.remove());
  sound.play('paper');
}

// Deals a shuffled stack and starts over once it is used up.
function deck(cards) {
  let left = [];
  return async () => {
    if (!left.length) left = shuffle(await cards());
    return left.pop();
  };
}
const nextMeme = {
  goose: deck(async () => [...t('memes'), ...(await ownMemes('goose'))]),
  booh: deck(async () => [...t('memesBooh'), ...(await ownMemes('booh'))]),
};

const makeNote = () => litter('scrap note', `<p>${esc(deal('notes'))}</p>`);
const makeStick = () => litter('stick', STICK);

const sprite = (pose) => `<div class="sprite ${pose}"></div>`;
const picture = (file) => `<img src="${file}.webp" alt="">`;
const SCENES = {
  shades: sprite('idle') + SHADES,
  inhale: sprite('blink') + sprite('honk'),
  stick: sprite('carry') + STICK,
  chart: CHART + sprite('honk'),
  brain: picture('scenes/goose-brain'),
  tools: picture('scenes/goose-tools'),
  calendar: picture('scenes/goose-calendar'),
  ghost: picture('booh/wave'),
  ghostIdle: picture('booh/idle'),
  ghostBrain: picture('scenes/booh-brain'),
  ghostTools: picture('scenes/booh-tools'),
  ghostCalendar: picture('scenes/booh-calendar'),
};

async function makeMeme() {
  const meme = await nextMeme[who]();
  if (meme instanceof Blob) {
    const el = litter('scrap meme', '<img alt="">');
    const img = el.querySelector('img');
    img.src = URL.createObjectURL(meme);
    await img.decode();
    const scale = Math.min(420 / img.naturalWidth, (innerHeight * 0.55) / img.naturalHeight);
    el.style.width = `${img.naturalWidth * scale}px`;
    return el;
  }
  const [scene, above, below] = meme;
  return litter('scrap meme', `<figure class="${scene} ${who === 'booh' ? 'haunted' : ''}"><b>${esc(above)}</b><div>${SCENES[scene] ?? sprite(scene)}</div><b>${esc(below)}</b></figure>`);
}

// The sprite flips around the feet, which sit left of its middle.
const artLeft = (b = g) => (b.who === 'goose' && b.dir < 0 ? b.x - CHARACTERS.goose.w * 0.16 : b.x);
// Screen position of a point in her drawing, whichever way she faces.
const across = (x) => (g.dir > 0 ? g.x + x : artLeft() + GW - x);

// How far the beak moves in each walking frame, the point where it holds things, and its upper half.
const NOD = [[0, 0], [0.7, 2.6], [0, 0], [-1.2, -3], [-1.6, -3.4], [-2.4, -2.8], [-1.6, -2.8], [-0.4, -1.3]];
const MOUTH = {
  up: { grip: [128, 77], upper: [[116.5, 74.6], [119.3, 70.6], [120, 66.2], [125, 66], [128, 69.6], [132, 72.2], [136, 74.2], [137, 76.5], [136, 78.6], [131, 77.9], [125.5, 76.6]] },
  down: { grip: [116, 88], upper: [[109, 76.8], [113.4, 76.4], [117.7, 72.5], [122.2, 74], [122.6, 80], [125, 91], [122.5, 94.2], [119.5, 91], [110, 80.6]] },
};

function mouth() {
  if (g.row === 2 && g.col === POSE.peckDown) return { ...MOUTH.down, nod: [0, 0] };
  if (g.row === 2 && g.col === POSE.peckGround) return { ...MOUTH.down, nod: [0, 50] };
  return { ...MOUTH.up, nod: NOD[g.row === 1 ? g.col : 0] };
}

// One knock against the glass: she leans in towards whoever sits behind it.
function lunge() {
  gooseEl.classList.add('knocking');
  setTimeout(() => gooseEl.classList.remove('knocking'), 150);
}

function beak() {
  if (who === 'booh') return { x: g.x + GW / 2 + g.dir * 34, y: g.y + 56 + (parseFloat(getComputedStyle(art).translate.split(' ')[1]) || 0) };
  const { grip, nod } = mouth();
  return { x: across(grip[0] + nod[0]), y: g.y + grip[1] + nod[1] };
}

function drawJaw() {
  jaw.hidden = !(errand?.held && who === 'goose');
  if (jaw.hidden) return;
  const { upper, nod } = mouth();
  jaw.style.clipPath = `polygon(${upper.map(([x, y]) => `${x + nod[0]}px ${y + nod[1]}px`)})`;
  jaw.style.translate = `${g.x}px ${g.y}px`;
  jaw.style.scale = art.style.scale;
  jaw.style.backgroundPosition = art.style.backgroundPosition;
}

// The goose holds things between the halves of her beak, Sir Booh in his hand.
const take = (el) => (who === 'goose' ? gooseEl.after(el) : gooseEl.before(el));

// Where a thing is held: paper by the rim of its near edge, a stick near its end, the pointer by its tail.
const PINCH = 0.45;
const stickEnd = () => (g.dir > 0 ? 26 : 102);

function hold(el, now) {
  const { x, y } = beak();
  const step = Math.sin((g.walked / STRIDE) * Math.PI * 2);
  let [ax, ay, turn] = [stickEnd(), 21, g.dir * (3 * step - 8)];
  // Paper is heavy and slides along the floor, it does not follow the nodding head.
  if (el.matches('.scrap')) {
    el.style.left = `${x - (g.dir > 0 ? 4 : el.offsetWidth - 4)}px`;
    el.style.top = `${g.y + MOUTH.up.grip[1] - el.offsetHeight * PINCH}px`;
    el.style.rotate = '0deg';
    return;
  }
  if (el.matches('.pointer')) [ax, ay, turn] = [...(el.matches('.hand') ? [14, 26] : el.matches('.ibeam') ? [6, 26] : [12, 24]), 203 + 16 * Math.sin(now / 150)];
  if (el.matches('.crayon')) [ax, ay, turn] = [8, 12, -14];
  if (el.matches('.can')) [ax, ay, turn] = [6, 30, g.dir * -70];
  // The duck hangs from the back of its head and looks where she looks.
  if (el.matches('.duck')) [ax, ay, turn] = [27, 6, g.dir * 4 * step];
  el.style.scale = el.matches('.duck') && g.dir < 0 ? '-1 1' : '';
  el.style.left = `${x - ax}px`;
  el.style.top = `${y - ay}px`;
  el.style.transformOrigin = `${ax}px ${ay}px`;
  el.style.rotate = `${turn}deg`;
}

// She bends down, closes her beak on something and comes up with it.
const SNAP_MS = 220;

function grab(act, bite, then) {
  const mine = { next() {} };
  errand = mine;
  setAct(act, 520);
  setTimeout(() => {
    if (errand !== mine) return;
    if (act === 'snap') sound.play('snap');
    else if (who === 'booh') sound.play('whoosh', 0.5);
    Object.assign(mine, bite());
  }, SNAP_MS);
  setTimeout(() => errand === mine && then(), 500);
}

function putDown(el, x = el.offsetLeft, y = el.offsetTop) {
  gooseEl.before(el);
  el.style.left = `${clamp(x, 8, innerWidth - el.offsetWidth - 8)}px`;
  el.style.top = `${clamp(y, 8, innerHeight - el.offsetHeight - 60)}px`;
  el.style.transformOrigin = '';
  el.style.scale = '';
  el.style.rotate = `${(Math.random() * 8 - 4).toFixed(1)}deg`;
}

function letGo() {
  const { held } = errand;
  errand = null;
  putDown(held);
  g.pause = 2500;
  if (held.matches('.stick')) shout(t('stickHere'), { ms: 2200 });
  else if (held.matches('.duck')) shout(deal('ducks'), { ms: 2400 });
  else if (settings.pranks.shout) honk();
}

// The stick flies, the goose runs after it and brings it back to the pointer.
function throwStick() {
  if (busy()) return;
  const el = stage.querySelector('.thing.stick') ?? makeStick();
  gooseEl.before(el);
  hold(el);
  el.offsetWidth;
  el.classList.add('flying');
  const spot = randomSpot();
  el.style.left = `${spot.x}px`;
  el.style.top = `${spot.y + 60}px`;
  el.style.rotate = '720deg';
  setTimeout(() => {
    el.classList.remove('flying');
    putDown(el);
    runFor(el);
  }, 750);
}

function runFor(el) {
  if (busy()) return;
  const [reach, depth] = MOUTH.down.grip;
  g.dir = el.offsetLeft + el.offsetWidth / 2 > g.x + GW / 2 ? 1 : -1;
  const x = el.offsetLeft + stickEnd();
  g.target = {
    x: clamp(g.dir > 0 ? x - reach : x + reach + GW * 0.16 - GW, -GW / 2, innerWidth - GW / 2),
    y: clamp(el.offsetTop + 21 - depth - 50, -60, innerHeight - GH),
  };
  const bring = () => {
    g.target = { x: clamp(pointer.x - GW, 20, innerWidth - GW - 20), y: clamp(pointer.y - GH / 2, 60, innerHeight - GH - 60) };
  };
  const bite = () => {
    take(el);
    return { held: el, next: letGo, abort: () => putDown(el) };
  };
  errand = { next: () => grab('reach', bite, bring) };
}

// Off the screen for a while, then only the head comes back for a look.
function peek() {
  if (busy()) return;
  const side = nearSide();
  g.target = beyond(side);
  errand = { next: () => lookIn(side) };
}

function lookIn(side) {
  const goose = who === 'goose';
  const below = Math.random() < 0.4;
  const out = below ? { x: innerWidth * (0.2 + Math.random() * 0.6), y: innerHeight + 12 } : { ...beyond(side), y: clamp(g.y, 120, innerHeight - GH - 60) };
  const edge = goose ? [-92, innerWidth - 24] : [-42, innerWidth - 38];
  const seen = below ? { x: out.x, y: innerHeight - (goose ? 64 : 72) } : { x: edge[side < 0 ? 0 : 1], y: out.y };
  const mine = {
    peek: below ? 'below' : 'side',
    next() {
      setAct('honk', 2600);
      shout(deal(goose ? 'peeks' : 'peeksBooh'), { ms: 2400 });
      sound.play('ask');
      setTimeout(() => {
        if (errand !== mine) return;
        mine.next = () => {
          errand = null;
          Object.assign(g, beyond(side));
          g.target = wayBackIn(side);
        };
        g.target = out;
      }, 2700);
    },
    abort() {
      g.x = clamp(g.x, 0, innerWidth - GW);
      g.y = clamp(g.y, 0, innerHeight - GH - 40);
    },
  };
  errand = mine;
  Object.assign(g, out, { dir: below ? pick([1, -1]) : -side });
  setTimeout(() => errand === mine && (g.target = seen), 700 + Math.random() * 2500);
}

// Prints left in the mud on her feet, and where each foot comes down in the drawing.
const MUD = 26;
const FEET = { 1: [63, 143], 4: [71, 136] };
const FLAT = 0.34;
let mud = 0;

function stepInMud() {
  if (busy()) return;
  const side = nearSide();
  g.target = beyond(side);
  errand = {
    next() {
      errand = null;
      mud = MUD;
      sound.play('mud');
      g.target = wayBackIn(side);
    },
  };
}

function leavePrint([x, y]) {
  const wet = mud-- / MUD;
  const el = thing('print', footprint(wet));
  el.style.left = `${across(x)}px`;
  el.style.top = `${g.y + y}px`;
  el.style.setProperty('--wet', wet);
  // The ground is seen at an angle, so prints are flatter than they are long.
  el.style.transform = `scaleY(${FLAT}) rotate(${Math.atan2(Math.sin(g.heading) / FLAT, Math.cos(g.heading)) + Math.PI / 2}rad)`;
  el.addEventListener('animationend', () => el.remove());
  stage.prepend(el);
}

function layEgg() {
  if (busy() || stage.querySelectorAll('.egg').length > 1) return;
  g.pause = 3500;
  setAct('lay', 1100);
  setTimeout(() => {
    if (busy()) return;
    const el = litter('egg', EGG);
    el.style.left = `${artLeft() + GW * (g.dir > 0 ? 0.08 : 0.6)}px`;
    el.style.top = `${g.y + GH - 36}px`;
    el.addEventListener('click', () => {
      el.remove();
      if (bubble.hidden && !open) shout(t('touchedEgg'), { ms: 2400 });
    });
    gooseEl.before(el);
    sound.play('egg');
  }, 1100);
}

// She hunts the pointer, carries it off in her beak and lets go further away.
const HUNT_MS = 6000;

function stealPointer(hostage = false) {
  if (busy()) return;
  errand = { chasing: true, until: performance.now() + HUNT_MS, next: () => grabPointer(hostage), via: detour() };
  stalk();
}

// A sneaky way round to the pointer, different every time.
function detour() {
  const [mx, my] = [(g.x + pointer.x - GW / 2) / 2, (g.y + pointer.y - GH / 2) / 2];
  const away = Math.atan2(pointer.y - g.y, pointer.x - g.x) + pick([1, -1]) * (Math.PI / 2);
  const far = 120 + Math.random() * 220;
  return { x: clamp(mx + Math.cos(away) * far, 0, innerWidth - GW), y: clamp(my + Math.sin(away) * far, 0, innerHeight - GH - 40) };
}

function stalk() {
  locatePointer();
  if (performance.now() > errand.until) {
    errand = null;
    g.target = null;
    return;
  }
  if (errand.via) {
    if (Math.hypot(errand.via.x - g.x, errand.via.y - g.y) > 30) {
      g.target = errand.via;
      return;
    }
    errand.via = null;
  }
  const [reach, depth] = MOUTH.down.grip;
  const ahead = pointer.x > g.x + GW / 2 ? reach : GW - reach - GW * 0.16;
  g.target = { x: clamp(pointer.x - ahead, -GW / 2, innerWidth - GW / 2), y: clamp(pointer.y - depth, -60, innerHeight - GH) };
}

// In the browser the stolen pointer is a drawing, so it copies the one the page shows right now.
function pointerLook() {
  const cursor = getComputedStyle(document.elementFromPoint(pointer.x, pointer.y) ?? document.body).cursor;
  if (/pointer|grab/.test(cursor)) return ['hand', HAND];
  if (/text/.test(cursor)) return ['ibeam', IBEAM];
  return ['arrow', ARROW];
}

function grabPointer(hostage) {
  const [kind, look] = pointerLook();
  const el = desktop ? null : thing(`pointer ${kind}`, look);
  const giveBack = () => {
    errand = null;
    el?.remove();
    document.body.classList.remove('robbed');
  };
  const bite = () => {
    if (el) take(el);
    document.body.classList.add('robbed');
    return {
      held: el,
      pointer: true,
      abort: giveBack,
      next() {
        if (hostage) return ransom(this, giveBack);
        giveBack();
        g.pause = 2500;
        shout(t('gotPointer'), { ms: 1800 });
      },
    };
  };
  grab('snap', bite, () => {
    g.target = wayBackIn(g.x < innerWidth / 2 ? 1 : -1);
  });
}
document.addEventListener('pointerdown', () => errand?.pointer && dropEverything(), true);

// On steroids she keeps the pointer and leaves a note made of cut-out letters. Any click buys it back.
const RANSOM_MS = 9000;

function ransom(held, giveBack) {
  g.target = null;
  const letter = (c) => `<i style="--r:${(Math.random() * 16 - 8).toFixed(0)}deg;--c:${pick(['#f6e27a', '#fff', '#f4b3c2', '#b9e2f5', '#d9d9d9'])};--f:${pick(['serif', 'sans-serif', 'monospace', 'cursive'])}">${c}</i>`;
  const note = thing('ransom', t('ransom').split(' ').map((word) => `<b>${letters(word).map(letter).join('')}</b>`).join(' '));
  note.dir = direction();
  note.style.left = `${clamp(g.x + (g.dir > 0 ? GW + 10 : -250), 10, innerWidth - 260)}px`;
  note.style.top = `${clamp(g.y + 10, 40, innerHeight - 200)}px`;
  gooseEl.before(note);
  sound.play('paper');
  const free = () => {
    clearTimeout(timer);
    giveBack();
    note.remove();
    shout(deal('hostages'), { ms: 2200 });
  };
  held.abort = free;
  const timer = setTimeout(() => errand === held && (errand = null, free()), RANSOM_MS);
}

function dragPointer() {
  const { x, y } = beak();
  const { LogicalPosition } = window.__TAURI__.dpi;
  window.__TAURI__.window.getCurrentWindow().setCursorPosition(new LogicalPosition(x, y));
}

// A window she may shove: the pretend one in the browser, the one in front on a real desktop.
async function windowInFront() {
  if (desktop) {
    const found = await invoke('front_window');
    return found && { ...found, moveTo: (x) => invoke('move_window', { id: found.id, x: Math.round(x * devicePixelRatio) }) };
  }
  if (guest) return null;
  const el = document.querySelector('#backdrop .window:not(.settings)');
  const r = el.getBoundingClientRect();
  return { x: r.left, y: r.top, w: r.width, h: r.height, moveTo: (x) => (el.style.left = `${x}px`) };
}

async function pushWindow() {
  if (busy()) return;
  errand = { next() {} };
  const mine = errand;
  const win = await windowInFront();
  if (errand !== mine) return;
  const dir = win && win.x + win.w / 2 < innerWidth / 2 ? 1 : -1;
  // With her neck stretched out the beak reaches the far end of her frame and rests on the edge.
  const start = win && (dir > 0 ? win.x - GW + 4 : win.x + win.w - 4);
  if (!win || start < -GW || start > innerWidth) {
    errand = null;
    return;
  }
  g.target = { x: start, y: clamp(win.y + win.h / 2 - GH / 2, 20, innerHeight - GH - 60) };
  errand.next = () => {
    sound.play('scrape');
    errand = {
      shoving: true,
      each: () => win.moveTo(win.x + g.x - start),
      next() {
        errand = null;
        g.pause = 2500;
        honk();
      },
    };
    g.target = { x: g.x + dir * 190, y: g.y };
  };
}

// What can be dragged around with the pointer.
const LOOSE = '.scrap, .thing.stick, .thing.duck, .thing.ball';
stage.addEventListener('pointerdown', (e) => {
  const el = e.target.closest(LOOSE);
  if (!el || e.button !== 0 || e.target.closest('button') || el === errand?.held) return;
  el.setPointerCapture(e.pointerId);
  if (el.matches('.duck')) TOYS.jealous(el);
  const ox = el.offsetLeft - e.clientX;
  const oy = el.offsetTop - e.clientY;
  drag = { thing: el };
  el.onpointermove = (m) => {
    el.style.left = `${clamp(m.clientX + ox, 0, innerWidth - el.offsetWidth)}px`;
    el.style.top = `${clamp(m.clientY + oy, 0, innerHeight - el.offsetHeight)}px`;
  };
  el.onpointerup = el.onpointercancel = () => {
    el.onpointermove = el.onpointerup = el.onpointercancel = null;
    drag = null;
    if (el.matches('.stick')) runFor(el);
  };
});

function draw(now) {
  gooseEl.style.transform = `translate(${g.x}px, ${g.y}px)`;
  gooseEl.classList.toggle('leaning', errand?.peek === 'side');
  gooseEl.style.setProperty('--dir', g.dir);
  // Sir Booh waves with the arm behind him, so he leans in the other way round.
  const spin = pirouette(now);
  const flip = who === 'booh' && errand?.peek === 'side' ? -1 : spin?.dir ?? 1;
  art.style.scale = `${g.dir * g.size * flip} ${g.hanging ? -1 : g.size}`;
  if (who === 'goose') {
    // In the water her feet paddle out of sight, so she glides in a still pose.
    const [col, row] = gooseEl.classList.contains('swimming') ? [POSE.idle, 2] : frame(now);
    if (row === 2 && col === POSE.peckGround && !(g.row === 2 && g.col === POSE.peckGround)) sound.play('peck');
    if (g.act === 'walk' && col !== g.col) {
      if (col % 4 === 0) sound.step();
      if (mud && FEET[col] && !g.hanging) leavePrint(FEET[col]);
    }
    Object.assign(g, { col, row });
    art.style.setProperty('--mud', mud / MUD);
    const turn = facing();
    gooseEl.classList.toggle('toward', turn === 'toward');
    gooseEl.classList.toggle('away', turn === 'away');
    const was = g.turn;
    g.turn = turn ? (turn === 'away' ? 4 : 0) + (Math.floor((g.walked / STRIDE) * 4) & 3) : null;
    // Her steps on the way to the glass and back, where she does not count as walking.
    if (g.approaching && g.turn !== was && g.turn % 2 === 0) sound.step();
    art.style.backgroundPosition = turn ? `${-g.turn * GW}px 0` : `${-col * GW}px ${-row * GH}px`;
  }
  if (who === 'booh') {
    showPose(art, spin?.pose ?? ghostPose(now));
    sound.loop('wind', g.act !== 'walk' ? 0 : rampage ? 2.2 : 1, 0.4);
  }
  if (!bubble.hidden) seat(bubble);
  if (open) seat(panel);
  if (errand?.held) hold(errand.held, now);
  sound.loop('slide', ((errand?.backwards && errand.held) || errand?.shoving) && g.act === 'walk' ? 0.8 : 0);
  drawJaw();
  if (errand?.pointer && desktop) dragPointer();
  errand?.each?.();
}

const everyFrame = new Set();

function drawVisitor(v, moving, now) {
  v.el.style.transform = `translate(${v.x}px, ${v.y}px)`;
  const figure = v.el.firstElementChild;
  figure.style.scale = `${v.dir} 1`;
  if (v.who === 'booh') return showPose(figure, moving ? `fly${1 + beat(now, 220)}` : 'wave');
  const [col, row] = moving ? [Math.floor((v.walked / STRIDE) * 8) & 7, 0] : [POSE.honk, 2];
  figure.style.backgroundPosition = `${-col * CHARACTERS.goose.w}px ${-row * CHARACTERS.goose.h}px`;
}

const shared = {
  CHARACTERS, ART, g, stage, gooseEl, pointer, everyFrame,
  get errand() { return errand; },
  set errand(next) { errand = next; },
  width: () => GW,
  height: () => GH,
  isOpen: () => open,
  across, busy, quiet, wild, cluttered, clamp, nearSide, beyond, wayBackIn, randomSpot, locatePointer,
  setAct, lunge, windowInFront, shout, fill, seat, deal, honk, screenshot, startle, scare, thing, litter, take, putDown, beak, drawVisitor, showPose, turned, fetchFromOutside, artLeft, stealPointer,
  art: () => art,
  dragging: () => drag?.thing,
  quietBubble: () => bubble.hidden && !open,
};
Object.assign(PRANKS, nonsense(shared));
const TOYS = toys(shared);
Object.assign(PRANKS, TOYS.pranks, steroids(shared), { party: () => party(shared) });

// The window, or the frame in somebody else's page, lets clicks through everywhere except over these boxes.
let sentHits = '';
let sentAt = 0;
function sendHits(now) {
  if (now - sentAt < 33) return;
  const box = (el) => {
    const r = el.getBoundingClientRect();
    return { x: r.left, y: r.top, w: r.width, h: r.height };
  };
  const rects = gone ? [] : drag || document.querySelector('.window.settings, .tilting')
    ? [{ x: 0, y: 0, w: innerWidth, h: innerHeight }]
    : [{ x: artLeft() + 12, y: g.y + (g.hanging ? GH : 6), w: GW - 24, h: GH - 6 }, ...[...windows, ...stage.querySelectorAll(`${LOOSE}, .egg, .thing button, .thing.cage, .lamp, .answers`)].filter((el) => el.checkVisibility()).map(box)];
  const robbed = document.body.classList.contains('robbed');
  const json = JSON.stringify([robbed, ...rects.map((r) => [r.x, r.y, r.w, r.h].map(Math.round))]);
  if (json === sentHits) return;
  sentHits = json;
  sentAt = now;
  if (desktop) invoke('set_hit_rects', { rects });
  else {
    parent.postMessage({ hits: rects, robbed, scheme: getComputedStyle(document.documentElement).colorScheme }, '*');
    // The frame has to be open before the finger comes down on one of her windows.
    const open = finger && windows.find((el) => el.checkVisibility());
    if (!open) return;
    const { x, y, w, h } = box(open);
    parent.postMessage({ x: x + w / 2, y: y + h / 2 }, '*');
  }
}

let last = performance.now();
function tick(now) {
  const dt = Math.min(0.05, (now - last) / 1000);
  last = now;
  if (who && !gone) {
    if (!drag || drag.thing) move(dt);
    draw(now);
    everyFrame.forEach((fn) => fn(now, dt));
  }
  if (desktop || guest) sendHits(now);
  requestAnimationFrame(tick);
}

// A picture of the real screen to play with, where the system hands one out.
async function screenshot() {
  const bytes = await Promise.resolve(invoke('screenshot')).catch(() => {});
  if (!bytes) return null;
  const width = new DataView(bytes).getUint32(0, true);
  const picture = new ImageData(new Uint8ClampedArray(bytes, 4), width);
  const canvas = document.createElement('canvas');
  canvas.className = 'screen';
  canvas.width = width;
  canvas.height = picture.height;
  canvas.getContext('2d').putImageData(picture, 0, 0);
  return canvas;
}

function openPanel() {
  open = true;
  menu.hidden = true;
  dropEverything();
  hush();
  if (!task || task.phase === 'done') task = { phase: 'ask' };
  g.target = null;
  setAct('idle');
  renderPanel();
  const side = seat(panel);
  if (side !== 'bottom') g.dir = side === 'left' ? 1 : -1;
  if (desktop) window.__TAURI__.window.getCurrentWindow().setFocus();
  panel.querySelector('[name=q]')?.focus();
}

function closePanel() {
  session?.stop();
  session = null;
  task = null;
  open = false;
  g.pause = 600;
  if (quiet()) g.target = corner();
  renderPanel();
}

const brainName = () => {
  const brain = settings.brains.find((b) => b.id === settings.brain);
  return brain?.name || BRAIN_NAMES[brain?.client] || t('thatBrain');
};

const ui = {
  step(id, action) {
    task.log.push({ kind: 'step', id, ...describe(action), status: 'run' });
    renderPanel();
  },
  stepDone(id, { failed, unasked }) {
    const s = task.log.find((e) => e.id === id);
    if (s) Object.assign(s, { status: failed ? 'skip' : 'ok', unasked });
    renderPanel();
  },
  say(text) {
    task.log.push({ kind: 'say', text });
    renderPanel();
  },
  confirm(id, action) {
    if (task.trusted) return true;
    return new Promise((resolve) => {
      const s = task.log.find((e) => e.id === id) ?? task.log.findLast((e) => e.kind === 'step' && e.status === 'run');
      if (s) s.status = 'wait';
      task.confirm = { ...describe(action), resolve, step: s };
      setAct('ask');
      sound.play('ask');
      renderPanel();
    });
  },
  done({ text, problem, ...params }) {
    if (!task || task.phase === 'done') return;
    const failed = Boolean(problem);
    const result = failed ? t(`problem.${problem}`, { name: brainName(), ...params }) : text || t(task.refused ? 'leftIt' : 'justDone');
    const said = task.log.at(-1);
    if (said?.kind === 'say' && said.text === result) task.log.pop();
    // Not every agent reports the end of each step.
    task.log.filter((e) => e.status === 'run' || e.status === 'wait').forEach((e) => (e.status = failed ? 'skip' : 'ok'));
    Object.assign(task, { phase: 'done', result, failed, confirm: null });
    setAct(failed ? 'idle' : 'honk', 700);
    sound.play(failed ? 'fail' : 'done');
    renderPanel();
  },
};

async function send(text) {
  text = text.trim();
  if (!text) return;
  task = { phase: 'work', prompt: text, log: [], confirm: null };
  renderPanel();
  if (!agent.demo && !settings.brains.length) return ui.done({ problem: 'noBrain' });
  try {
    session = await agent.start(text, ui);
  } catch (e) {
    if (e instanceof Locked) lockPanel(text);
    else ui.done({ problem: e.id ?? 'said', ...(e.params ?? { text: e.message }) });
  }
}

function lockPanel(prompt) {
  task = { phase: 'lock', prompt };
  renderPanel();
  panel.querySelector('[name=password]')?.focus();
}

function answer(ok) {
  const c = task.confirm;
  if (c.step) c.step.status = ok ? 'run' : 'skip';
  task.refused = !ok;
  task.confirm = null;
  setAct('idle');
  renderPanel();
  c.resolve(ok);
}

const esc = (s) => String(s ?? '').replace(/[&<>"]/g, (c) => ({ '&': '&amp;', '<': '&lt;', '>': '&gt;', '"': '&quot;' })[c]);
const mark = { run: '<span class="spin"></span>', wait: '?', ok: '✓', skip: '○' };

const steps = (list) =>
  `<ol class="steps">${list
    .map((s) => `<li class="${s.status}"><i>${mark[s.status]}</i><span>${esc(s.label)}${s.status === 'skip' ? ` <em>${t('skipped')}</em>` : ''}${s.unasked ? ` <em>${t('unasked')}</em>` : ''}</span></li>`)
    .join('')}</ol>`;

const confirmCard = (c) =>
  `<div class="confirm"><strong>${t('confirmTitle')}</strong><p>${esc(c.label)}</p>${c.path ? `<p class="path">${esc(c.path)}</p>` : ''}${c.detail ? `<pre>${esc(c.detail)}</pre>` : ''}
   <div class="row"><button class="primary" data-act="allow">${t('allow')}</button><button data-act="deny">${t('deny')}</button><button data-act="trust">${t('allowAll')}</button></div></div>`;

const askForm = () =>
  `<form><textarea name="q" rows="2" aria-label="${t('ask')}"></textarea>
   <button class="primary" type="submit">${t('send')}</button></form>
   <div class="chips">${t('examples').map((e, i) => `<button type="button" data-act="example" data-i="${i}">${esc(e)}</button>`).join('')}</div>
   <div class="toybar"><span>${t('toys')}</span>${Object.keys(TOYS.toys).filter((id) => who === 'goose' || id !== 'crumbs').map((id) => `<button type="button" data-act="toy" data-toy="${id}">${t(`toy.${id}`)}</button>`).join('')}</div>`;

const lockForm = () =>
  `<form><input type="password" name="password" aria-label="${t('password')}"><button class="primary" type="submit">${t('send')}</button></form>` +
  (sessionStorage.getItem('goose-password') ? `<p class="said err">${t('wrongPassword')}</p>` : '');

const head = (title) =>
  `<header><span class="title">${title}</span><button class="x" data-act="close" aria-label="${t('close')}">×</button></header>`;

const demoNote = () => (agent.demo ? `<p class="demo">${t('demo')}</p>` : '');

const footer = () =>
  task.phase === 'work'
    ? `<div class="row end"><button data-act="stop">${t('stop')}</button></div>`
    : `<div class="row end"><button class="primary" data-act="new">${t('newTask')}</button><button data-act="close">${t('close')}</button></div>`;

const resultText = () => `<p class="said ${task.failed ? 'err' : ''}">${esc(task.result)}</p>`;

// The big bubble shows the whole task as a running log.
function talk() {
  if (task.phase === 'lock') return head(t('password')) + lockForm();
  if (task.phase === 'ask') return head(`<small>${esc(nameOf())}</small>${t('ask')}`) + askForm() + demoNote();
  const state = task.confirm ? t('waiting') : task.phase === 'done' ? t(task.failed ? 'failed' : 'done') : t('working');
  const log = task.log
    .map((e) => (e.kind === 'say' ? `<p class="said">${esc(e.text)}</p>` : steps([e])))
    .join('');
  return (
    head(`<span class="state ${task.confirm ? 'wait' : task.phase}">${state}</span>`) +
    `<h2>${esc(task.prompt)}</h2><div class="log">${log}</div>` +
    (task.confirm ? confirmCard(task.confirm) : '') +
    (task.phase === 'done' ? resultText() : '') +
    footer()
  );
}

function renderPanel() {
  panel.hidden = !open;
  if (!open) return;
  panel.innerHTML = `<svg><path/></svg><div class="talk">${talk()}</div>`;
  panel.lastChild.scrollTop = panel.lastChild.scrollHeight;
}

panel.addEventListener('submit', (e) => {
  e.preventDefault();
  const form = new FormData(e.target);
  if (task.phase === 'lock') {
    sessionStorage.setItem('goose-password', form.get('password'));
    send(task.prompt);
  } else {
    send(form.get('q'));
  }
});
panel.addEventListener('keydown', (e) => {
  if (e.key === 'Enter' && !e.shiftKey && e.target.name === 'q') {
    e.preventDefault();
    send(e.target.value);
  }
});
panel.addEventListener('click', (e) => {
  const b = e.target.closest('[data-act]');
  if (!b) return;
  const act = b.dataset.act;
  if (act === 'close') closePanel();
  if (act === 'example') send(t('examples')[b.dataset.i]);
  if (act === 'toy') {
    closePanel();
    dropEverything();
    TOYS.toys[b.dataset.toy]();
  }
  if (act === 'trust') task.trusted = true;
  if (['allow', 'trust', 'deny'].includes(act)) answer(act !== 'deny');
  if (act === 'stop') {
    session?.stop();
    ui.done({ problem: 'ended' });
  }
  if (act === 'new') {
    task = { phase: 'ask' };
    renderPanel();
    panel.querySelector('[name=q]')?.focus();
  }
});

function renderMenu(x, y) {
  menu.innerHTML =
    `<p>${esc(nameOf())}</p>` +
    (quiet() ? '' : `<button data-m="meme">${t('bringMeme')}</button>`) +
    (who === 'goose' && !quiet() ? `<button data-m="note">${t('bringNote')}</button><button data-m="stick">${t('throwStick')}</button>` : '') +
    (lyingAround().length ? `<button data-m="tidy">${t('tidy')}</button>` : '') +
    '<hr>' +
    `<button data-m="sound">${t(settings.sound ? 'soundOff' : 'soundOn')}</button>` +
    `<button data-m="settings">${t('settings')}</button>` +
    (desktop ? `<button data-m="quit">${t('quit')}</button>` : '');
  menu.hidden = false;
  menu.style.left = `${clamp(x, 4, innerWidth - menu.offsetWidth - 4)}px`;
  menu.style.top = `${clamp(y, 4, innerHeight - menu.offsetHeight - 4)}px`;
}

menu.addEventListener('click', (e) => {
  const b = e.target.closest('button');
  if (!b) return;
  menu.hidden = true;
  const { m } = b.dataset;
  if (m === 'note' || m === 'meme') PRANKS[m]();
  if (m === 'stick') throwStick();
  if (m === 'tidy') tidyUp();
  if (m === 'sound') change({ sound: !settings.sound });
  if (m === 'settings') openSettings();
  if (m === 'quit') invoke('quit');
});

async function openSettings() {
  if (desktop) return invoke('open_settings', { title: t('settings') });
  if (document.querySelector('.window.settings')) return;
  const css = document.createElement('link');
  css.rel = 'stylesheet';
  css.href = 'settings/main.css';
  document.head.prepend(css);
  const { mount } = await import('./settings/settings.js');
  const el = document.createElement('div');
  el.className = 'window settings';
  el.innerHTML = `<div class="bar">${t('settings')}<button aria-label="${t('close')}">×</button></div><div id="settings"></div>`;
  document.querySelector('#backdrop .taskbar').before(el);
  const unmount = mount(el.lastChild);
  el.querySelector('button').addEventListener('click', () => {
    unmount();
    css.remove();
    el.remove();
  });
}

gooseEl.addEventListener('contextmenu', (e) => {
  e.preventDefault();
  renderMenu(e.clientX, e.clientY);
});

gooseEl.addEventListener('pointerdown', (e) => {
  if (e.button !== 0) return;
  gooseEl.setPointerCapture(e.pointerId);
  drag = { sx: e.clientX, sy: e.clientY, ox: g.x, oy: g.y, moved: false };
});
gooseEl.addEventListener('pointermove', (e) => {
  if (!drag || drag.thing) return;
  const dx = e.clientX - drag.sx;
  const dy = e.clientY - drag.sy;
  if (!drag.moved && Math.hypot(dx, dy) < 5) return;
  if (!drag.moved) dropEverything();
  if (!drag.moved) sound.play(who === 'goose' ? 'hiss' : 'moan');
  drag.moved = true;
  g.target = null;
  g.x = clamp(drag.ox + dx, 0, innerWidth - GW);
  g.y = clamp(drag.oy + dy, 0, innerHeight - GH);
  if (Math.abs(dx) > 2) g.dir = Math.sign(dx);
  setAct('carried');
});
function greet() {
  if (open) closePanel();
  else openPanel();
  startle();
}
gooseEl.addEventListener('pointerup', () => {
  const clicked = drag && !drag.moved;
  drag = null;
  setAct('idle');
  if (clicked) greet();
});

document.addEventListener('keydown', (e) => {
  if (e.key === 'Escape') {
    menu.hidden = true;
    if (open) closePanel();
  }
});
document.addEventListener('pointerdown', (e) => {
  if (!menu.hidden && !menu.contains(e.target)) menu.hidden = true;
});

clock({
  pointer,
  tell(item, events) {
    if (!who || open || gone || errand?.waiting || errand?.held || drag) return false;
    TELL[item.kind](item, events);
    return true;
  },
});

if (settings.helper) setCharacter(settings.helper);
else showPicker();
if (location.hash === '#settings') openSettings();
if (desktop) {
  window.__TAURI__.event.listen('again', openSettings);
  window.__TAURI__.event.listen('update', ({ payload }) => payload.kind === 'ready' && molt());
}
setAct('idle');
requestAnimationFrame(tick);
