// The voices are synthesized, everything else is a CC0 recording in sounds/.
import { minutesOf, onChange, ownHonks, settings } from './store.js';

let ctx = null;
let out = null;
let noise = null;
let volume = null;
let muted = false;

function night() {
  const [from, to] = settings.nightHours;
  if (!settings.night || !from || !to) return false;
  const now = new Date().getHours() * 60 + new Date().getMinutes();
  const [a, b] = [minutesOf(from), minutesOf(to)];
  return a <= b ? now >= a && now < b : now >= a || now < b;
}

function applyVolume() {
  if (volume) volume.gain.value = settings.sound && !muted ? settings.volume / 120 : 0;
}
onChange(applyVolume);

export function mute(on) {
  muted = on;
  applyVolume();
}

function ready() {
  if (!settings.sound || muted || night()) return false;
  if (!ctx) useContext(new AudioContext());
  if (ctx.state === 'suspended') ctx.resume();
  return true;
}

export function useContext(context) {
  ctx = context;
  out = ctx.createDynamicsCompressor();
  volume = ctx.createGain();
  applyVolume();
  out.connect(volume).connect(ctx.destination);
  loops = {};
  noise = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate);
  const data = noise.getChannelData(0);
  for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
  clips = Object.fromEntries(CLIPS.map((name) => [name, decode(`sounds/${name}.mp3`)]));
  for (const name of Object.keys(tunes)) clips[name] = tunes[name].then(({ file }) => file && decode(file));
}

// The desktop app answers a missing file with its start page and status 200, so only the parser can tell.
const json = (url) => fetch(url).then((r) => r.json());

// Honks dropped into sounds/own/ next to the app, listed in honks.json, come before the built-in voice.
let shipped = [];
json('sounds/own/honks.json')
  .then((names) => (shipped = names.map((name) => `sounds/own/${name}`)))
  .catch(() => {});

// What the band can play, with the second each beat falls on, because no band keeps an even tempo.
// sounds/own/ can name another recording.
const score = (name) =>
  json(`sounds/own/${name}.json`)
    .catch(() => json(`sounds/${name}.json`))
    .catch(() => ({ beats: [] }));
const tunes = { march: score('march'), polka: score('polka') };

const voices = () => {
  const own = ownHonks();
  return own.length ? own : shipped;
};

// Gain node that follows [seconds, level] points and feeds the output.
function envelope(t, points, to = out) {
  const gain = ctx.createGain();
  gain.gain.setValueAtTime(0, t);
  for (const [at, level] of points) gain.gain.linearRampToValueAtTime(level, t + at);
  gain.connect(to);
  return gain;
}

function filter(type, freq, q, to) {
  const f = ctx.createBiquadFilter();
  f.type = type;
  f.frequency.value = freq;
  f.Q.value = q;
  f.connect(to);
  return f;
}

function tone(type, t, length, pitches, to) {
  const osc = ctx.createOscillator();
  osc.type = type;
  osc.frequency.setValueAtTime(pitches[0][1], t);
  for (const [at, hz] of pitches.slice(1)) osc.frequency.exponentialRampToValueAtTime(hz, t + at);
  for (const node of [to].flat()) osc.connect(node);
  osc.start(t);
  osc.stop(t + length);
  return osc;
}

function hiss(t, length, to) {
  const src = ctx.createBufferSource();
  src.buffer = noise;
  src.connect(to);
  src.start(t, Math.random(), length);
}

// A goose voice cracks upward and falls off again; the three bands give it its nasal sound.
export function honk(pitch = 1) {
  if (!ready()) return;
  const own = voices();
  if (own.length) return void start(decode(own[Math.floor(Math.random() * own.length)]), 1);
  const t = ctx.currentTime;
  const p = pitch * (0.94 + Math.random() * 0.12);
  const env = envelope(t, [[0.015, 0.9], [0.09, 0.55], [0.12, 1], [0.24, 0.8], [0.36, 0]]);
  const bands = [[750, 5], [1250, 7], [2600, 6]].map(([hz, q]) => filter('bandpass', hz * p, q, env));
  const curve = [[0, 290 * p], [0.1, 340 * p], [0.12, 470 * p], [0.22, 440 * p], [0.36, 300 * p]];
  tone('sawtooth', t, 0.37, curve, bands);
  tone('square', t, 0.37, curve.map(([at, hz]) => [at, hz * 1.012]), bands);
  hiss(t, 0.1, filter('bandpass', 1800, 1, envelope(t, [[0.01, 0.12], [0.1, 0]])));
}

// The honk after a deep breath: her voice held like a horn blast for as long as the breath lasts,
// with an octave lower underneath, driven into the limiter so it is the loudest thing she ever says.
export async function bellow(seconds = 2) {
  if (!ready()) return;
  const own = voices();
  const clip = own.length ? await decode(own[Math.floor(Math.random() * own.length)]) : null;
  const t = ctx.currentTime;
  const drive = ctx.createWaveShaper();
  drive.curve = Float32Array.from({ length: 1024 }, (_, i) => Math.tanh(3 * (i / 511.5 - 1)));
  drive.connect(out);
  const env = envelope(t, [[0.03, 1], [seconds - 0.35, 0.85], [seconds, 0]], drive);
  if (!clip) {
    const bands = [[750, 5], [1250, 7], [2600, 6]].map(([hz, q]) => filter('bandpass', hz * 0.85, q, env));
    const curve = [[0, 250], [0.12, 400], [seconds - 0.3, 380], [seconds, 260]];
    tone('sawtooth', t, seconds, curve, bands);
    tone('square', t, seconds, curve.map(([at, hz]) => [at, hz * 0.5]), bands);
    return;
  }
  start(clip, 1.2);
  for (const [rate, level] of [[1, 1.4], [0.5, 0.9]]) hold(clip, t, seconds, rate, level, env);
}

// The middle of the honk, where the pitch holds, laid down again and again in overlapping
// slices, so it carries on without a click until she runs out of air.
function hold(clip, t, seconds, rate, level, to) {
  const length = clip.duration * 0.4;
  const slice = length / rate;
  for (let at = 0; at < seconds; at += slice / 2) {
    const src = ctx.createBufferSource();
    const gain = ctx.createGain();
    src.buffer = clip;
    src.playbackRate.value = rate;
    gain.gain.setValueAtTime(0, t + at);
    gain.gain.linearRampToValueAtTime(level, t + at + slice / 2);
    gain.gain.linearRampToValueAtTime(0, t + at + slice);
    src.connect(gain).connect(to);
    src.start(t + at, clip.duration * (0.28 + Math.random() * 0.04), length);
  }
}

export function peep() {
  if (!ready()) return;
  const t = ctx.currentTime;
  const p = 0.9 + Math.random() * 0.25;
  for (const at of Math.random() < 0.5 ? [0] : [0, 0.13]) {
    const env = envelope(t + at, [[0.008, 0.35], [0.07, 0.2], [0.1, 0]]);
    tone('sine', t + at, 0.11, [[0, 3600 * p], [0.04, 4100 * p], [0.1, 2500 * p]], env);
  }
}

// A soft kick against a ball or an egg.
export function thump(level = 1) {
  if (!ready()) return;
  const t = ctx.currentTime;
  const env = envelope(t, [[0.005, 0.9 * level], [0.16, 0]]);
  tone('sine', t, 0.17, [[0, 190], [0.15, 65]], env);
  hiss(t, 0.03, filter('lowpass', 900, 0.7, envelope(t, [[0.002, 0.3 * level], [0.03, 0]])));
}

export const rubber = () => play('duck');

// Knuckles on the glass from the inside.
export const knock = () => play('knock');

export function splash() {
  if (!ready()) return;
  const t = ctx.currentTime;
  hiss(t, 0.6, filter('bandpass', 1300, 0.6, envelope(t, [[0.01, 0.8], [0.12, 0.45], [0.6, 0]])));
  for (const at of [0.05, 0.14, 0.22]) {
    const env = envelope(t + at, [[0.004, 0.25], [0.07, 0]]);
    tone('sine', t + at, 0.08, [[0, 600 + Math.random() * 500], [0.07, 1500 + Math.random() * 600]], env);
  }
}

const any = (name, count) => `${name}-${1 + Math.floor(Math.random() * count)}`;

export const boo = (big = false) => play(big ? 'bigboo' : any('boo', 4));

// Sir Booh's word for everything he says, from the same ghost voice as his moaning.
export const hoot = () => play(any('hoo', 3), 0.7);

const CLIPS = [
  'step-1', 'step-2', 'step-3', 'step-4', 'ask', 'done', 'egg', 'gust', 'hiss', 'horn', 'knife', 'mud', 'paper', 'peck', 'wind', 'wings',
  'cackle', 'crack', 'crayon', 'flock', 'knock', 'spray', 'moan', 'scrape', 'snap', 'squeak', 'whoosh', 'giggle', 'fail', 'snore', 'slide', 'duck', 'typing', 'inhale', 'tap',
  'boo-1', 'boo-2', 'boo-3', 'boo-4', 'bigboo', 'hoo-1', 'hoo-2', 'hoo-3',
];
let clips = {};
const decode = async (url) => ctx.decodeAudioData(await (await fetch(url)).arrayBuffer());

async function start(clip, level, rate = 1, from = 0) {
  const src = ctx.createBufferSource();
  const gain = ctx.createGain();
  gain.gain.value = level;
  src.playbackRate.value = rate;
  src.buffer = await clip;
  src.connect(gain).connect(out);
  src.start(0, from);
  return { src, gain };
}

let band = null;

// The band strikes up `from` seconds into the tune and plays until it is silenced.
export async function strikeUp(name, from = 0) {
  silence();
  if (!ready()) return;
  const mine = (band = { beats: [] });
  const [{ beats }, clip] = await Promise.all([tunes[name], clips[name]]);
  if (band !== mine || !clip) return;
  const playing = await start(clip, 0.8, 1, from);
  Object.assign(mine, playing, { beats, since: ctx.currentTime - from });
  if (band !== mine) playing.src.stop();
}

// Ends the music and says how many seconds into the tune it was.
export function silence(ease = 0.4) {
  const { src, gain, since } = band ?? {};
  band = null;
  if (!src) return 0;
  gain.gain.setTargetAtTime(0, ctx.currentTime, ease);
  src.stop(ctx.currentTime + ease * 5);
  return ctx.currentTime - since;
}

// How many beats into the tune the band is, or null while it is not playing.
// Without a sound device the clock of the context stands still.
export function beat() {
  if (!band?.src || ctx.state !== 'running') return null;
  const { beats, since } = band;
  const at = ctx.currentTime - since;
  const next = beats.findIndex((second) => second > at);
  if (next < 1) return null;
  const last = beats[next - 1];
  return next - 1 + (at - last) / (beats[next] - last);
}

// Sir Booh's mouth follows his voice, also with the sound turned off.
const MOUTHS = { boo: ['boo', 0.75], bigboo: ['boo', 0.9], hoo: ['talk', 0.5], cackle: ['laugh', 1.6], giggle: ['laugh', 1.35], moan: ['boo', 1.8] };
let voice = { mouth: null, until: 0 };

export function mouth() {
  return performance.now() < voice.until ? voice.mouth : null;
}

export function play(name, level = 1) {
  const [kind, seconds] = MOUTHS[name.replace(/-\d$/, '')] ?? [];
  if (kind) voice = { mouth: kind, until: performance.now() + 1000 * seconds };
  if (ready()) start(clips[name], level);
}

export const step = () => play(any('step', 4), 0.5);

let loops = {};

// A clip that runs until it is turned down to 0, like the wind while Sir Booh flies.
export function loop(name, level, ease = 0.08) {
  let l = loops[name];
  if (!l) {
    if (!level || !ready()) return;
    l = loops[name] = { level: 0, gain: ctx.createGain() };
    l.gain.gain.value = 0;
    l.gain.connect(out);
    const src = ctx.createBufferSource();
    src.loop = true;
    src.connect(l.gain);
    clips[name].then((clip) => {
      src.buffer = clip;
      // An mp3 starts and ends with a little padding, which would click on every turn.
      src.loopStart = 0.03;
      src.loopEnd = clip.duration - 0.03;
      src.start(0, 0.03);
    });
  }
  if (l.level === level) return;
  l.level = level;
  l.gain.gain.setTargetAtTime(level, ctx.currentTime, ease);
}
