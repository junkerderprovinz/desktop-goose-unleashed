// The settings, shared by every page of hers. All run on the same origin, so localStorage
// holds them and a channel tells the others about a change.
import { keep } from './book.js';
import { channel as open, local } from './storage.js';

const KEY = 'goose-settings';

// The nonsense each helper is capable of, in the order the settings show it.
export const PRANKS_OF = {
  goose: ['shout', 'note', 'meme', 'peek', 'peck', 'mouse', 'windows', 'mud', 'egg', 'fetch', 'feather', 'nap', 'goslings', 'flock', 'ceiling', 'scribble', 'photo', 'dialog', 'visit', 'ball', 'eggball', 'duck', 'puddle', 'brood', 'newspaper'],
  booh: ['shout', 'meme', 'peek', 'peck', 'lights', 'vanish', 'fog', 'giggle', 'photo', 'dialog', 'visit'],
  raccoon: ['shout', 'meme', 'peek', 'peck', 'mouse', 'tub', 'bin', 'shells', 'climb', 'glass', 'torch', 'safe', 'windows', 'fetch', 'nap', 'photo', 'dialog', 'visit', 'ball'],
};

// Only on steroids, and each can still be switched off.
export const WILD_OF = {
  goose: ['crack', 'hostage', 'army', 'tilt', 'graffiti', 'tantrum'],
  booh: ['poltergeist', 'behind', 'editor', 'castle', 'party'],
  raccoon: ['heist', 'avalanche', 'foam', 'pots', 'coffee', 'hostage', 'graffiti'],
};

// What the helpers are called until somebody knows better.
export const NAMES = { goose: 'Lady Honk', booh: 'Sir Booh', raccoon: 'Lord Loot' };
export const HELPERS = Object.keys(NAMES);

const defaults = {
  helper: null,
  names: { goose: '', booh: '', raccoon: '' },
  mode: 'normal',
  rate: 'normal',
  pranks: Object.fromEntries(['chase', ...HELPERS.flatMap((helper) => [...PRANKS_OF[helper], ...WILD_OF[helper]])].map((id) => [id, true])),
  sound: true,
  volume: 60,
  doneSound: 'kalimba',
  night: true,
  nightHours: ['22:00', '07:00'],
  brains: [{ id: 1, client: 'claude-code', command: 'claude' }],
  brain: 1,
  // What makes her pictures, with the fields of a brain.
  painter: null,
  ask: 'always',
  folder: 'goose-work',
  tools: [],
  sight: true,
  calendars: [],
  feeds: [],
  lead: 10,
  stubborn: true,
  digest: false,
  digestAt: '08:00',
  water: false,
  breaks: false,
  home: false,
  homeAt: '17:30',
  theme: 'system',
  oled: false,
  shape: 'soft',
  accent: '',
  tone: '',
  toneStrength: 'soft',
  language: 'system',
  autostart: false,
  fullscreen: true,
  hats: { goose: 'none', booh: 'none', raccoon: 'none' },
  specialDays: true,
  steps: true,
  sleepy: true,
  ideas: false,
  // The widest the speech bubble gets and the height of the one a wish is written in, once somebody pulled at it.
  bubble: [],
  // Whether the thoughts above an answer lie open.
  thoughts: false,
};

// A prank that came with an update must not make noise in quiet mode, so it waits among the loud ones.
function pranksOf({ mode, pranks, loud }) {
  if (mode !== 'quiet' || !loud) return { pranks: { ...defaults.pranks, ...pranks } };
  const fresh = Object.keys(defaults.pranks).filter((id) => !(id in loud));
  return { pranks: { ...pranks, ...Object.fromEntries(fresh.map((id) => [id, false])) }, loud: { ...defaults.pranks, ...loud } };
}

function load() {
  const saved = JSON.parse(local.getItem(KEY)) ?? {};
  return { ...defaults, ...saved, ...pranksOf(saved), hats: { ...defaults.hats, ...saved.hats }, names: { ...defaults.names, ...saved.names } };
}

export let settings = load();

const channel = open();
const listeners = new Set();
const pokes = new Set();

channel.onmessage = ({ data }) => {
  if (data === 'changed') reload();
  else pokes.forEach((fn) => fn(data));
};

function reload() {
  settings = load();
  listeners.forEach((fn) => fn());
}

export const nameOf = (helper = settings.helper) => settings.names[helper] || NAMES[helper];

export function change(patch) {
  keep(KEY, JSON.stringify({ ...settings, ...patch }));
  channel.postMessage('changed');
  reload();
}

// Quiet mode starts with every prank off, and whatever was on before comes back with the noise.
export function setMode(mode) {
  if (mode === settings.mode) return;
  if (mode === 'quiet') {
    const off = Object.fromEntries(Object.keys(settings.pranks).map((id) => [id, false]));
    return change({ mode, pranks: off, loud: settings.pranks });
  }
  change({ mode, ...(settings.mode === 'quiet' && settings.loud ? { pranks: settings.loud, loud: null } : {}) });
}

export function onChange(fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

export const poke = (what) => channel.postMessage(what);
export function onPoke(fn) {
  pokes.add(fn);
  return () => pokes.delete(fn);
}

const HONKS = 'goose-honks';
export const ownHonks = () => JSON.parse(local.getItem(HONKS)) ?? [];
export function setOwnHonks(dataUrls) {
  keep(HONKS, JSON.stringify(dataUrls));
  poke('honks');
}

// Pictures are too big for localStorage, so they live in a small database with a pile for each helper.
function shelf(helper, mode, work) {
  return new Promise((resolve, reject) => {
    const open = indexedDB.open('goose-piles', 2);
    open.onupgradeneeded = () => {
      const there = open.result.objectStoreNames;
      HELPERS.filter((name) => !there.contains(name)).forEach((name) => open.result.createObjectStore(name, { autoIncrement: true }));
    };
    open.onerror = () => reject(open.error);
    open.onsuccess = () => {
      const store = open.result.transaction(helper, mode);
      const request = work(store.objectStore(helper));
      store.oncomplete = () => {
        open.result.close();
        resolve(request?.result);
      };
      store.onerror = () => reject(store.error);
    };
  });
}

export const ownMemes = (helper) => shelf(helper, 'readonly', (s) => s.getAll());

/** Set from a change of the pictures until the program has them. */
export const MEMES_DUE = 'goose-memes-due';

async function restack(helper, work) {
  await shelf(helper, 'readwrite', work);
  keep(MEMES_DUE, Date.now());
  poke('memes');
}
export const addMemes = (helper, files) => restack(helper, (s) => files.forEach((f) => s.add(f)));
export const clearMemes = (helper) => restack(helper, (s) => s.clear());

const ACCENT = '#fcc419';

function inkOn(hex) {
  const [r, g, b] = hex.match(/\w\w/g).map((c) => (parseInt(c, 16) / 255) ** 2.2);
  return 0.2126 * r + 0.7152 * g + 0.0722 * b > 0.18 ? '#1b1a17' : '#fff';
}

// Theme and accent of her own windows; the settings window adds the rest of the look.
export function showTheme() {
  const root = document.documentElement;
  if (settings.theme === 'system') delete root.dataset.theme;
  else root.dataset.theme = settings.theme;
  root.toggleAttribute('data-oled', settings.oled);
  const accent = settings.accent.startsWith('#') ? settings.accent : ACCENT;
  root.style.setProperty('--tint', accent);
  root.style.setProperty('--tint-ink', inkOn(accent));
}

const SPOKEN = [
  'en', 'de', 'fr', 'es', 'it', 'pt', 'nl', 'pl', 'ru', 'uk', 'cs', 'sv', 'da', 'fi', 'no', 'tr', 'el', 'hu', 'ro', 'ja', 'ko',
  'zh', 'ar', 'he', 'th', 'vi', 'bg', 'sk', 'sl', 'hr', 'sr', 'lt', 'lv', 'et', 'is', 'ca', 'gl', 'eu', 'id', 'ms', 'hi', 'fa',
];
const code = (navigator.language || 'en').toLowerCase().split('-')[0];
// Browsers name the two ways of writing Norwegian.
const system = code === 'nb' || code === 'nn' ? 'no' : code;

// The language picked, and the one the texts are in: English stands in for those without a translation.
export const language = () => (settings.language === 'system' ? system : settings.language);
export const spoken = () => (SPOKEN.includes(language()) ? language() : 'en');
export const direction = () => (['ar', 'he', 'fa'].includes(spoken()) ? 'rtl' : 'ltr');
