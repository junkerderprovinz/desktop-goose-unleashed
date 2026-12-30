import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';
import { setImmediate as later } from 'node:timers/promises';
import { speaker } from '../src/speaker.js';

let ctx;
let locked;
let now;

class Param {
  steps = [];
  setValueAtTime(value, at) { this.steps.push([at, value]); }
  linearRampToValueAtTime(value, at) { this.steps.push([at, value]); }
  exponentialRampToValueAtTime(value, at) { this.steps.push([at, value]); }
  setTargetAtTime(value, at, ease) { this.target = { value, ease }; }
}

class Part {
  constructor(more) { Object.assign(this, more); }
  connect(to) { return (this.to = to); }
  start(...when) { this.started = when; }
  stop(at) { Object.assign(this, { stopped: at, ended: true }); }
}

class Context {
  state = locked ? 'suspended' : 'running';
  sampleRate = 100;
  currentTime = 10;
  parts = [];
  constructor() {
    ctx = this;
    this.waiting = new Promise((open) => (this.unlock = () => ((this.state = 'running'), open())));
  }
  resume() { return this.state === 'running' ? Promise.resolve() : this.waiting; }
  add(more) {
    const part = new Part(more);
    this.parts.push(part);
    return part;
  }
  createGain() { return this.add({ gain: new Param() }); }
  createDynamicsCompressor() { return this.add({}); }
  createWaveShaper() { return this.add({}); }
  createOscillator() { return this.add({ frequency: new Param() }); }
  createBufferSource() { return this.add({ playbackRate: new Param() }); }
  createBiquadFilter() { return this.add({ frequency: new Param(), Q: new Param() }); }
  createBuffer(_, length) { return { getChannelData: () => new Float32Array(length) }; }
  async decodeAudioData(url) {
    if (url.includes('broken')) throw new Error('no sound');
    return { url, duration: 2 };
  }
  playing() { return this.parts.filter((p) => p.started && p.playbackRate); }
}

const files = { 'sounds/march.json': { file: 'sounds/march.mp3', beats: [0.5, 1, 1.5] }, 'sounds/polka.json': { file: 'sounds/polka.mp3', beats: [1] } };

beforeEach(() => {
  ctx = null;
  locked = false;
  now = 0;
  globalThis.AudioContext = Context;
  globalThis.performance = { now: () => now };
  globalThis.fetch = async (url) => ({ arrayBuffer: async () => url, json: async () => files[url] ?? JSON.parse('<') });
});

const make = (...honks) => speaker(() => honks);

test('nothing opens the sound before there is something to hear', async () => {
  const sound = make();
  sound.volume(0.5);
  sound.loop('wind', 0, 0.4);
  assert.equal(ctx, null);
  await sound.clip('paper', 0.8);
  await later();
  assert.equal(ctx.parts[1].gain.value, 0.5);
  sound.volume(0);
  assert.equal(ctx.parts[1].gain.value, 0);
  const [paper] = ctx.playing();
  assert.deepEqual([paper.buffer.url, paper.to.gain.value, paper.started], ['sounds/paper.mp3', 0.8, [0, 0]]);
});

test('a gesture opens the sound unless it is turned off', () => {
  const sound = make();
  sound.wake();
  assert.equal(ctx, null);
  sound.volume(0.5);
  sound.wake();
  assert.ok(ctx);
});

test('what she did before the first gesture stays unheard', async () => {
  locked = true;
  const sound = make();
  const old = sound.clip('mud', 1);
  now = 4000;
  const fresh = sound.clip('honk-1', 1);
  now = 4020;
  ctx.unlock();
  await Promise.all([old, fresh]);
  await later();
  assert.deepEqual(ctx.playing().map((p) => p.buffer.url), ['sounds/honk-1.mp3']);
});

test('she honks in her own voice or in the one she was given', async () => {
  const sound = make();
  await sound.honk(1.3);
  await later();
  assert.match(ctx.playing()[0].buffer.url, /^sounds\/honk-[1-4]\.mp3$/);
  assert.equal(ctx.playing()[0].playbackRate.value, 1.3);
  const own = make('data:audio/mp3;base64,AAAA');
  await own.honk(1);
  await later();
  assert.equal(ctx.playing()[0].buffer.url, 'data:audio/mp3;base64,AAAA');
});

test('a loop goes on at the level it was last given', async () => {
  const sound = make();
  sound.loop('wind', 1, 0.4);
  await later();
  sound.loop('wind', 0, 0.4);
  const [wind, ...others] = ctx.playing();
  assert.equal(others.length, 0);
  assert.deepEqual([wind.loop, wind.loopStart, wind.loopEnd], [true, 0.03, 1.97]);
  assert.deepEqual(wind.to.gain.target, { value: 0, ease: 0.4 });
});

test('the band tells how far it has come until it is silenced', async () => {
  const sound = make();
  assert.deepEqual(await sound.band('march', 1.5), [0.5, 1, 1.5]);
  ctx.currentTime = 12;
  assert.equal(sound.second(), 3.5);
  const [band] = ctx.playing();
  assert.deepEqual([band.started, band.to.gain.value], [[0, 1.5], 0.8]);
  sound.silence(0.2);
  assert.equal(sound.second(), undefined);
  assert.equal(band.stopped, 13);
});

test('a band silenced before it could start stays silent', async () => {
  const sound = make();
  const beats = sound.band('polka', 0);
  sound.silence(0.4);
  assert.equal(await beats, null);
  assert.equal(ctx.playing().length, 0);
});

test('the loudest honk lasts two seconds and ends without a click', async () => {
  const sound = make();
  await sound.bellow();
  await later();
  const envelope = ctx.parts.find((p) => p.gain?.steps.length === 4);
  assert.deepEqual(envelope.gain.steps, [[10, 0], [10.03, 1], [11.65, 0.85], [12, 0]]);
  const rates = new Set(ctx.playing().map((p) => p.playbackRate.value));
  assert.deepEqual([...rates].sort(), [0.5, 1]);
});

test('peeps, kicks and splashes need no file', async () => {
  const sound = make();
  await sound.peep();
  await sound.thump(0.5);
  await sound.splash();
  const tones = ctx.parts.filter((p) => p.started && p.frequency);
  assert.ok(tones.length >= 5);
  const kick = tones.find((p) => p.frequency.steps[0][1] === 190);
  assert.deepEqual(kick.to.gain.steps, [[10, 0], [10.005, 0.45], [10.16, 0]]);
  assert.deepEqual(ctx.parts.filter((p) => p.Q).map((p) => [p.type, p.frequency.value, p.Q.value]), [['lowpass', 900, 0.7], ['bandpass', 1300, 0.6]]);
});

test('out of sight the loops are silent while everything else goes on', async () => {
  const sound = make();
  sound.loop('wind', 1, 0.4);
  sound.hide(true);
  await sound.clip('horn', 1);
  await later();
  const [wind, horn] = ctx.playing();
  assert.equal(wind.to.to.gain.value, 0);
  assert.notEqual(horn.to.to, wind.to.to);
  sound.hide(false);
  assert.equal(wind.to.to.gain.value, 1);
});

test('a loop that starts out of sight waits until somebody looks', async () => {
  const sound = make();
  sound.hide(true);
  sound.loop('snore', 1, 0.4);
  await later();
  assert.equal(ctx.playing()[0].to.to.gain.value, 0);
});

test('a noise whose clip took too long to arrive stays unheard', async () => {
  const load = globalThis.fetch;
  const { promise, resolve } = Promise.withResolvers();
  globalThis.fetch = (url) => promise.then(() => load(url));
  const sound = make();
  sound.clip('mud', 1);
  sound.honk(1);
  sound.bellow();
  sound.loop('wind', 1, 0.4);
  await later();
  now = 4000;
  resolve();
  await later();
  assert.deepEqual(ctx.playing().map((p) => p.buffer.url), ['sounds/wind.mp3']);
});

test('turning the sound off ends what is playing, but neither the loops nor the band', async () => {
  const sound = make();
  sound.volume(0.5);
  sound.loop('wind', 1, 0.4);
  await sound.band('march', 0);
  await sound.clip('paper', 1);
  await sound.bellow();
  await sound.splash();
  await later();
  sound.volume(0);
  const sources = ctx.parts.filter((p) => p.started);
  const [wind, band, ...rest] = sources;
  assert.deepEqual([wind.buffer.url, band.buffer.url], ['sounds/wind.mp3', 'sounds/march.mp3']);
  assert.deepEqual([wind.stopped, band.stopped], [undefined, undefined]);
  assert.ok(rest.length > 5);
  assert.ok(rest.every((p) => p.ended));
});

test('new honks fade out the old ones', async () => {
  const sound = make('data:audio/mp3;base64,AAAA');
  await sound.honk(1);
  await later();
  sound.hush();
  const [honk] = ctx.playing();
  assert.equal(honk.to.gain.target.value, 0);
  assert.ok(honk.stopped > 10);
});

test('a honk the browser cannot play gives way to one of hers', async () => {
  const sound = make('data:audio/broken;base64,AAAA');
  await sound.honk(1);
  await later();
  assert.match(ctx.playing()[0].buffer.url, /^sounds\/honk-[1-4]\.mp3$/);
});
