// Links a window to the program behind it, which keeps the settings, the honks and the memes in files of its own.
import { HELPERS, MEMES_DUE, ownHonks, ownMemes } from './store.js';

const invoke = (...args) => window.__TAURI__.core.invoke(...args);

const base64 = (blob) =>
  new Promise((resolve, reject) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result.split(',')[1]);
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(blob);
  });

async function wav(url) {
  const file = await (await fetch(url)).arrayBuffer();
  const sound = await new OfflineAudioContext(1, 1, 44100).decodeAudioData(file);
  const channels = Array.from({ length: Math.min(sound.numberOfChannels, 2) }, (_, i) => sound.getChannelData(i));
  const size = 2 * channels.length;
  const view = new DataView(new ArrayBuffer(44 + sound.length * size));
  const text = (at, letters) => [...letters].forEach((c, i) => view.setUint8(at + i, c.charCodeAt()));
  text(0, 'RIFF');
  view.setUint32(4, view.byteLength - 8, true);
  text(8, 'WAVEfmt ');
  view.setUint32(16, 16, true);
  view.setUint16(20, 1, true);
  view.setUint16(22, channels.length, true);
  view.setUint32(24, sound.sampleRate, true);
  view.setUint32(28, sound.sampleRate * size, true);
  view.setUint16(32, size, true);
  view.setUint16(34, 16, true);
  text(36, 'data');
  view.setUint32(40, sound.length * size, true);
  for (let i = 0; i < sound.length; i++) {
    channels.forEach((channel, c) => view.setInt16(44 + i * size + 2 * c, Math.max(-1, Math.min(1, channel[i])) * 32767, true));
  }
  return base64(new Blob([view]));
}

// The program reads the common kinds itself. A web view knows a few more, which travel as wav, but without the
// right plugins on Linux it never answers.
const READS = /^data:audio\/(mpeg|mp3|(x-)?flac|(x-|x-pn-|vnd\.)?wave?)[;,]/;
const PATIENCE = 5000;

async function honk(url) {
  const raw = url.split(',')[1];
  if (READS.test(url)) return raw;
  return Promise.race([wav(url).catch(() => raw), new Promise((done) => setTimeout(done, PATIENCE, raw))]);
}

// She never holds up a picture larger than this, not even on a sharp screen.
const WIDE = 1260;

async function png(file) {
  const picture = new Image();
  picture.src = URL.createObjectURL(file);
  try {
    await picture.decode();
    const shrink = Math.min(1, WIDE / picture.naturalWidth);
    // Older WebKits have no OffscreenCanvas.
    const canvas = document.createElement('canvas');
    canvas.width = picture.naturalWidth * shrink;
    canvas.height = picture.naturalHeight * shrink;
    canvas.getContext('2d').drawImage(picture, 0, 0, canvas.width, canvas.height);
    return canvas.toDataURL('image/png').split(',')[1];
  } finally {
    URL.revokeObjectURL(picture.src);
  }
}

// What cannot be read could not be heard or seen before either.
const packed = async (files, pack) => (await Promise.allSettled(files.map(pack))).flatMap((done) => done.value ?? []);

export const honks = () => packed(ownHonks(), honk);
export async function memes() {
  const piles = HELPERS.map(async (helper) => [helper, await packed(await ownMemes(helper), png)]);
  return Object.fromEntries(await Promise.all(piles));
}

const KEY = 'goose-settings';
const channel = new BroadcastChannel('goose');

let trouble = '';
async function save() {
  const unsaved = await invoke('changed', { settings: JSON.parse(localStorage.getItem(KEY)) }).then(() => '', String);
  if (unsaved !== trouble) channel.postMessage({ unsaved });
  trouble = unsaved;
}

async function sendHonks() {
  const unheard = await invoke('honks', { files: await honks() });
  if (unheard?.length) channel.postMessage({ unheard });
}

// Large pictures take a while, and the window may be closed before they are through.
async function sendMemes() {
  const due = localStorage.getItem(MEMES_DUE);
  await invoke('memes', await memes());
  if (localStorage.getItem(MEMES_DUE) === due) localStorage.removeItem(MEMES_DUE);
}

// Whoever tries out a sound wants to hear the one picked just before, so nothing overtakes the files.
let sent = Promise.resolve();
const inTurn = (work) => (sent = sent.then(work).catch(console.warn));

// Only the settings have news for the program. The other windows hear them on the same channel.
if (location.pathname.startsWith('/settings/')) {
  channel.onmessage = ({ data }) => {
    if (data === 'changed') save();
    else if (data === 'honks') inTurn(sendHonks);
    else if (data === 'memes') inTurn(sendMemes);
    else inTurn(() => invoke('poke', { what: data }));
  };
  if (localStorage.getItem(MEMES_DUE)) inTurn(sendMemes);
}

window.__TAURI__.event.listen('settings', ({ payload }) => {
  localStorage.setItem(KEY, JSON.stringify(payload));
  channel.postMessage('changed');
});

// The menu of the browser offers to reload or print the window, so it only opens where it can copy or paste.
addEventListener('contextmenu', (e) => {
  if (!e.target.closest('input, textarea') && getSelection().isCollapsed) e.preventDefault();
});
