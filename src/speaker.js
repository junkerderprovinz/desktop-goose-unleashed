// Plays what she wants to be heard. Small noises are synthesized, everything else is a file in sounds/.

// What a finished task can sound like.
export const DONE = ['kalimba', 'wood', 'drop', 'bowl', 'chime', 'tada'];

const CLIPS = [
  'honk-1', 'honk-2', 'honk-3', 'honk-4', 'step-1', 'step-2', 'step-3', 'step-4', 'ask', 'egg', 'gust', 'hiss', 'horn', 'knife', 'mud', 'paper', 'peck', 'wind', 'wings',
  'cackle', 'crack', 'crayon', 'flock', 'knock', 'spray', 'moan', 'snap', 'squeak', 'whoosh', 'giggle', 'fail', 'snore', 'duck', 'typing', 'inhale', 'tap',
  'boo-1', 'boo-2', 'boo-3', 'boo-4', 'bigboo', 'hoo-1', 'hoo-2', 'hoo-3',
  'chitter-1', 'chitter-2', 'chitter-3', 'chitter-4', 'chirp-1', 'chirp-2', 'chirp-3', 'wash', 'clang-1', 'clang-2', 'clang-3', 'clang-4', 'crash', 'drum', 'slurp',
  'paw-1', 'paw-2', 'paw-3', 'paw-4', 'snore-raccoon', 'rattle',
  'drag-bin', 'drag-safe', 'drag-window', 'drag-paper', 'brushes', 'glass', 'cups', 'cage', 'lid', 'tilt',
  ...DONE.map((name) => `done-${name}`),
];
const TUNES = ['march', 'polka'];
const BREATH = 2;
// How long after its moment a noise still makes sense, in milliseconds.
const LATE = 500;
const HUSH = 0.05;

const json = (url) => fetch(url).then((r) => r.json());

// What the band can play, with the second each beat falls on. sounds/own/ can name another recording.
const score = (name) =>
  json(`sounds/own/${name}.json`)
    .catch(() => json(`sounds/${name}.json`))
    .catch(() => ({ beats: [] }));

/** ownHonks returns the addresses of the honks that take the place of the built-in ones. */
export function speaker(ownHonks) {
  let ctx = null;
  let out = null;
  let noise = null;
  let gain = null;
  let turning = null;
  let volume = 0;
  let clips = {};
  let tunes = {};
  let band = null;
  let hidden = false;
  // The sources that end by themselves, with the node that sets their level where there is one.
  const passing = new Map();
  const loops = {};

  const decode = async (url) => ctx.decodeAudioData(await (await fetch(url)).arrayBuffer());

  function open() {
    if (!ctx) {
      ctx = new AudioContext();
      out = ctx.createDynamicsCompressor();
      gain = ctx.createGain();
      gain.gain.value = volume;
      out.connect(gain).connect(ctx.destination);
      turning = ctx.createGain();
      turning.gain.value = hidden ? 0 : 1;
      turning.connect(out);
      noise = ctx.createBuffer(1, ctx.sampleRate * 2, ctx.sampleRate);
      const data = noise.getChannelData(0);
      for (let i = 0; i < data.length; i++) data[i] = Math.random() * 2 - 1;
      clips = Object.fromEntries(CLIPS.map((name) => [name, decode(`sounds/${name}.mp3`)]));
      tunes = Object.fromEntries(TUNES.map((name) => [name, score(name)]));
      for (const name of TUNES) clips[name] = tunes[name].then(({ file }) => file && decode(file));
    }
    if (ctx.state === 'suspended') ctx.resume();
  }

  // A browser keeps the sound locked until the first gesture. Noises from before must not go off all at once then.
  async function awake() {
    open();
    const asked = performance.now();
    await ctx.resume();
    return performance.now() - asked < LATE;
  }

  // On a slow line the first clips take a while, and then their moment is over as well.
  async function inTime(clip) {
    const asked = performance.now();
    const sound = await clip;
    return performance.now() - asked < LATE ? sound : null;
  }

  function pass(src, node) {
    passing.set(src, node);
    src.onended = () => passing.delete(src);
  }

  // Gain node that follows [seconds, level] points and feeds the output.
  function envelope(t, points, to = out) {
    const node = ctx.createGain();
    node.gain.setValueAtTime(0, t);
    for (const [at, level] of points) node.gain.linearRampToValueAtTime(level, t + at);
    node.connect(to);
    return node;
  }

  function filter(type, freq, q, to) {
    const f = ctx.createBiquadFilter();
    f.type = type;
    f.frequency.value = freq;
    f.Q.value = q;
    f.connect(to);
    return f;
  }

  function tone(t, length, pitches, to) {
    const osc = ctx.createOscillator();
    osc.type = 'sine';
    osc.frequency.setValueAtTime(pitches[0][1], t);
    for (const [at, hz] of pitches.slice(1)) osc.frequency.exponentialRampToValueAtTime(hz, t + at);
    osc.connect(to);
    pass(osc);
    osc.start(t);
    osc.stop(t + length);
  }

  function hiss(t, length, to) {
    const src = ctx.createBufferSource();
    src.buffer = noise;
    src.connect(to);
    pass(src);
    src.start(t, Math.random(), length);
  }

  async function start(clip, level, rate = 1, from = 0) {
    const src = ctx.createBufferSource();
    const node = ctx.createGain();
    node.gain.value = level;
    src.playbackRate.value = rate;
    src.buffer = await clip;
    src.connect(node).connect(out);
    src.start(0, from);
    return { src, gain: node };
  }

  async function play(clip, level, rate) {
    const sound = await inTime(clip);
    if (!sound) return;
    const { src, gain: node } = await start(sound, level, rate);
    pass(src, node);
  }

  function throat() {
    const own = ownHonks();
    const built = clips[`honk-${1 + Math.floor(Math.random() * 4)}`];
    return own.length ? decode(own[Math.floor(Math.random() * own.length)]).catch(() => built) : built;
  }

  // The middle of the honk, where the pitch holds, laid down again and again in overlapping
  // slices, so it carries on without a click until she runs out of air.
  function hold(clip, t, rate, level, to) {
    const length = clip.duration * 0.4;
    const slice = length / rate;
    for (let at = 0; at < BREATH; at += slice / 2) {
      const src = ctx.createBufferSource();
      const node = ctx.createGain();
      src.buffer = clip;
      src.playbackRate.value = rate;
      node.gain.setValueAtTime(0, t + at);
      node.gain.linearRampToValueAtTime(level, t + at + slice / 2);
      node.gain.linearRampToValueAtTime(0, t + at + slice);
      src.connect(node).connect(to);
      pass(src, node);
      src.start(t + at, clip.duration * (0.28 + Math.random() * 0.04), length);
    }
  }

  function silence(ease) {
    const { src, gain: node } = band ?? {};
    band = null;
    if (!src) return;
    node.gain.setTargetAtTime(0, ctx.currentTime, ease);
    src.stop(ctx.currentTime + ease * 5);
  }

  return {
    /** Unlocks the sound. Some browsers only let that happen inside the handler of a gesture. */
    wake() {
      if (volume) open();
    },

    volume(level) {
      volume = level;
      if (gain) gain.gain.value = level;
      if (level) return;
      for (const src of passing.keys()) src.stop();
      passing.clear();
    },

    /** Fades out what is playing, but neither the loops nor the band. */
    hush() {
      for (const [src, node] of passing) {
        node?.gain.setTargetAtTime(0, ctx.currentTime, HUSH);
        src.stop(ctx.currentTime + HUSH * 5);
      }
      passing.clear();
    },

    /** Out of sight nobody turns the loops down again, so they are silent for as long as that lasts. */
    hide(on) {
      hidden = on;
      if (turning) turning.gain.value = on ? 0 : 1;
    },

    async clip(name, level) {
      if (await awake()) play(clips[name], level);
    },

    // A clip that runs until it is turned down to 0, like the wind while Sir Booh flies.
    loop(name, level, ease) {
      let l = loops[name];
      if (!l) {
        if (!level) return;
        open();
        l = loops[name] = { level: 0, gain: ctx.createGain() };
        l.gain.gain.value = 0;
        l.gain.connect(turning);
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
    },

    async honk(pitch) {
      if (await awake()) play(throat(), 1, pitch);
    },

    // Her voice held like a horn blast for as long as the breath lasts, with an octave lower
    // underneath, driven into the limiter so it is the loudest thing she ever says.
    async bellow() {
      if (!(await awake())) return;
      const clip = await inTime(throat());
      if (!clip) return;
      const t = ctx.currentTime;
      const drive = ctx.createWaveShaper();
      drive.curve = Float32Array.from({ length: 1024 }, (_, i) => Math.tanh(3 * (i / 511.5 - 1)));
      drive.connect(out);
      const env = envelope(t, [[0.03, 1], [BREATH - 0.35, 0.85], [BREATH, 0]], drive);
      play(clip, 1.2);
      for (const [rate, level] of [[1, 1.4], [0.5, 0.9]]) hold(clip, t, rate, level, env);
    },

    async peep() {
      if (!(await awake())) return;
      const t = ctx.currentTime;
      const p = 0.9 + Math.random() * 0.25;
      for (const at of Math.random() < 0.5 ? [0] : [0, 0.13]) {
        const env = envelope(t + at, [[0.008, 0.35], [0.07, 0.2], [0.1, 0]]);
        tone(t + at, 0.11, [[0, 3600 * p], [0.04, 4100 * p], [0.1, 2500 * p]], env);
      }
    },

    // A soft kick against a ball or an egg.
    async thump(level) {
      if (!(await awake())) return;
      const t = ctx.currentTime;
      tone(t, 0.17, [[0, 190], [0.15, 65]], envelope(t, [[0.005, 0.9 * level], [0.16, 0]]));
      hiss(t, 0.03, filter('lowpass', 900, 0.7, envelope(t, [[0.002, 0.3 * level], [0.03, 0]])));
    },

    async splash() {
      if (!(await awake())) return;
      const t = ctx.currentTime;
      hiss(t, 0.6, filter('bandpass', 1300, 0.6, envelope(t, [[0.01, 0.8], [0.12, 0.45], [0.6, 0]])));
      for (const at of [0.05, 0.14, 0.22]) {
        const env = envelope(t + at, [[0.004, 0.25], [0.07, 0]]);
        tone(t + at, 0.08, [[0, 600 + Math.random() * 500], [0.07, 1500 + Math.random() * 600]], env);
      }
    },

    /** Strikes up `from` seconds into the tune and resolves to its beats once it plays, or to nothing if it was silenced before. */
    async band(tune, from) {
      silence(0.4);
      open();
      const mine = (band = {});
      const [{ beats }, clip] = await Promise.all([tunes[tune], clips[tune]]);
      if (band !== mine || !clip) return null;
      Object.assign(mine, await start(clip, 0.8, 1, from), { since: ctx.currentTime - from });
      if (band === mine) return beats;
      mine.src.stop();
      return null;
    },

    silence,

    /** How many seconds into the tune the band is. Without a sound device the clock of the context stands still. */
    second() {
      return band?.src && ctx.state === 'running' ? ctx.currentTime - band.since : undefined;
    },
  };
}
