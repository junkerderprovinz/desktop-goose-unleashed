// While the light is off the band plays and Sir Booh dances. The moment it goes on, he has done nothing at all.
import * as sound from './sound.js';

// How long he holds out if nobody turns on the light, and how long he plays innocent once somebody did.
const STAMINA = 45_000;
const INNOCENCE = 500;
// The pace of the dance while no band sets it.
const BEATS_PER_SECOND = 2.04;
const PHRASE = 8;
const SIZE = 1.35;

const COLOURS = [[255, 61, 127], [38, 198, 255], [255, 214, 10], [126, 235, 72], [178, 92, 255]];
const css = ([r, g, b], a) => `rgba(${r | 0},${g | 0},${b | 0},${a})`;
const TAU = Math.PI * 2;
const between = (lo, hi) => lo + Math.random() * (hi - lo);
const smooth = (k) => k * k * (3 - 2 * k);

const LIGHT_SWITCH =
  '<button><svg viewBox="0 0 64 92">' +
  '<rect x="2" y="2" width="60" height="88" rx="9" fill="#f5f1e6" stroke="#cfc8b8" stroke-width="1.5"/>' +
  '<rect x="13" y="15" width="38" height="62" rx="5" fill="#d9d2c2"/>' +
  '<g class="on"><path d="M15 17h34v29H15Z" fill="#e4dece"/><path d="M15 46h34v29H15Z" fill="#fffdf6"/></g>' +
  '<g class="off"><path d="M15 17h34v29H15Z" fill="#fffdf6"/><path d="M15 46h34v29H15Z" fill="#e4dece"/></g>' +
  '<rect class="neon" x="26" y="24" width="12" height="5" rx="2.5" fill="#b9a58c"/></svg></button>';

// Every move takes a phrase. `b` counts the beats in it and `hop` is how high he is between two of them.
const MOVES = [
  function bounce(b, hop) {
    const side = Math.floor(b) % 2 ? 1 : -1;
    return { y: -34 * hop, turn: side * 9 * hop, pose: side > 0 ? 'boo' : 'wave', dir: b < 4 ? 1 : -1 };
  },
  // Slapping knees and shoes, twice as fast as the beat.
  function slap(b) {
    const side = Math.floor(b * 2) % 2 ? 1 : -1;
    const quick = Math.abs(Math.sin(b * TAU));
    return { x: side * 6, y: -22 * quick, turn: side * 13, pose: side > 0 ? 'knock1' : 'knock2', dir: side };
  },
  // Once around in a good beat, then a wave until the next pair of beats.
  function twirl(b, hop) {
    const k = Math.min(1, (b - Math.floor(b / 2) * 2) / 1.3);
    return { x: 70 * Math.sin((b / PHRASE) * TAU), y: -16 * hop, ...(k < 1 ? { turns: 1 / 8 + smooth(k) } : { pose: 'wave', dir: 1 }) };
  },
  function sway(b, hop) {
    const lean = Math.sin(b * Math.PI * 0.5);
    return { x: 84 * lean, y: -10 * hop, turn: 17 * lean, together: true, pose: Math.floor(b / 2) % 2 ? 'giggle' : 'blink', dir: lean > 0 ? 1 : -1 };
  },
  function dash(b) {
    const a = (b / PHRASE) * TAU;
    const dir = Math.cos(a) > 0 ? 1 : -1;
    return { line: true, x: innerWidth * 0.27 * Math.sin(a), y: -46 * Math.abs(Math.sin(b * Math.PI * 0.5)), turn: 8 * dir, pose: Math.floor(b * 2) % 2 ? 'fly1' : 'fly2', dir };
  },
  function somersault(b) {
    const k = (b % 4) / 4;
    const air = Math.min(1, k / 0.75);
    return { y: -170 * Math.sin(air * Math.PI), turn: 360 * smooth(air), pose: air < 1 ? 'giggle' : 'boo', dir: b < 4 ? 1 : -1 };
  },
];

// Whoever lags behind makes the same move, only that many beats later.
function dance(beat, lag = 0) {
  const b = (beat % PHRASE) - lag;
  const part = b - Math.floor(b);
  const landing = Math.exp(-part * 7);
  const move = { x: 0, y: 0, turn: 0, width: 1, ...MOVES[Math.floor(beat / PHRASE) % MOVES.length](b, Math.sin(part * Math.PI)) };
  return { ...move, width: move.width * (1 + 0.12 * landing), height: 1 - 0.15 * landing };
}

// The dark room: a mirror ball, its flecks of light going round, coloured beams, notes and confetti.
function room(stage, behind) {
  const calm = matchMedia('(prefers-reduced-motion: reduce)').matches;
  const canvas = document.createElement('canvas');
  canvas.className = 'party';
  stage.insertBefore(canvas, behind);
  const c = canvas.getContext('2d');
  const W = innerWidth;
  const H = innerHeight;
  const scale = Math.min(devicePixelRatio, Math.sqrt(4e6 / (W * H)));
  canvas.width = W * scale;
  canvas.height = H * scale;
  c.scale(scale, scale);

  const R = Math.min(64, H * 0.08);
  const ball = { x: W / 2, y: H * 0.17 };
  const flecks = [];
  for (let row = -5; row <= 5; row++) {
    const tilt = (row / 5) * 1.05;
    const count = Math.round(26 * Math.cos(tilt));
    for (let i = 0; i < count; i++) flecks.push({ tilt, at: ((i + (row & 1) / 2) / count) * TAU, tint: (i * 7 + row * 3 + 100) % COLOURS.length, glow: between(0.35, 0.9) });
  }
  const tiles = Array.from({ length: 12 * 32 }, Math.random);
  const notes = [];
  const confetti = [];
  let shown = 0;
  let last = null;

  const colour = (i, beat) => COLOURS[(Math.floor(beat / 2) + i) % COLOURS.length];

  // One beam per colour, lying along the x axis, bright at the lamp and soft towards its edges.
  const reach = Math.hypot(W, H) * 1.1;
  const wide = W * 0.085;
  const beamOf = new Map(
    COLOURS.map((tint) => {
      const beam = document.createElement('canvas');
      [beam.width, beam.height] = [Math.ceil(reach / 2), Math.ceil(wide)];
      const b = beam.getContext('2d');
      const along = b.createLinearGradient(0, 0, beam.width, 0);
      for (const [at, a] of [[0, 0.75], [0.4, 0.34], [0.85, 0.08], [1, 0]]) along.addColorStop(at, css(tint, a));
      b.fillStyle = along;
      b.fillRect(0, 0, beam.width, beam.height);
      const half = Math.atan(beam.height / 2 / beam.width) / TAU;
      const across = b.createConicGradient(-Math.PI, -6, beam.height / 2);
      for (const [at, a] of [[-1, 0], [-0.6, 0.25], [-0.25, 0.85], [0, 1], [0.25, 0.85], [0.6, 0.25], [1, 0]]) across.addColorStop(0.5 + at * half, css([0, 0, 0], a));
      b.globalCompositeOperation = 'destination-in';
      b.fillStyle = across;
      b.fillRect(0, 0, beam.width, beam.height);
      return [tint, beam];
    }),
  );

  function beams(beat) {
    const lamps = [[-20, 0.32], [W * 0.27, 0.44], [W * 0.73, 0.56], [W + 20, 0.68]];
    lamps.forEach(([x, aim], i) => {
      const tx = W * (aim + (calm ? 0 : 0.24 * Math.sin(beat * 0.39 + i * 1.7)));
      const tint = colour(i, beat);
      c.save();
      c.translate(x, -30);
      c.rotate(Math.atan2(H + 30, tx - x));
      c.drawImage(beamOf.get(tint), 0, -wide, reach, wide * 2);
      c.restore();
      const pool = c.createRadialGradient(0, 0, 0, 0, 0, wide * 1.5);
      pool.addColorStop(0, css(tint, 0.5));
      pool.addColorStop(1, css(tint, 0));
      c.save();
      c.translate(tx, H * 0.93);
      c.scale(1, 0.24);
      c.fillStyle = pool;
      c.fillRect(-wide * 1.5, -wide * 1.5, wide * 3, wide * 3);
      c.restore();
    });
  }

  // Each mirror throws its fleck on a wall behind the ball, so the flecks stretch and speed up towards the sides.
  function sparkle(spin, beat) {
    for (const f of flecks) {
      const a = f.at + spin;
      const depth = Math.cos(a) * Math.cos(f.tilt);
      if (depth < 0.2) continue;
      const x = ball.x + ((Math.sin(a) * Math.cos(f.tilt)) / depth) * W * 0.24;
      const y = ball.y + H * 0.3 + (Math.sin(f.tilt) / depth) * H * 0.34;
      if (x < -40 || x > W + 40 || y < -40 || y > H + 40) continue;
      const size = 5.5 / Math.sqrt(depth);
      const tint = COLOURS[f.tint].map((v) => v + (255 - v) * 0.55);
      c.fillStyle = css(tint, f.glow * (0.65 + 0.35 * Math.exp(-(beat % 1) * 4)));
      c.beginPath();
      c.ellipse(x, y, size / depth, size, Math.atan2(y - ball.y, x - ball.x) * 0.4, 0, TAU);
      c.fill();
    }
  }

  function mirrorBall(spin, beat, drop) {
    const y = ball.y - (1 - drop) * (ball.y + R * 2);
    c.strokeStyle = 'rgba(200, 205, 220, 0.55)';
    c.lineWidth = 2;
    c.beginPath();
    c.moveTo(ball.x, 0);
    c.lineTo(ball.x, y - R);
    c.stroke();
    const halo = c.createRadialGradient(ball.x, y, R * 0.8, ball.x, y, R * 3.2);
    halo.addColorStop(0, css(colour(1, beat), 0.35));
    halo.addColorStop(1, css(colour(1, beat), 0));
    c.fillStyle = halo;
    c.fillRect(ball.x - R * 4, y - R * 4, R * 8, R * 8);
    c.fillStyle = '#1b1d28';
    c.beginPath();
    c.arc(ball.x, y, R, 0, TAU);
    c.fill();
    const [rows, around] = [12, 32];
    for (let row = 0; row < rows; row++) {
      const [t0, t1] = [((row + 0.06) / rows - 0.5) * Math.PI, ((row + 0.94) / rows - 0.5) * Math.PI];
      for (let i = 0; i < around; i++) {
        const [a0, a1] = [((i + 0.06) / around) * TAU + spin, ((i + 0.94) / around) * TAU + spin];
        const mid = (a0 + a1) / 2;
        if (Math.cos(mid) < 0.04) continue;
        const own = tiles[row * around + i];
        // A mirror flashes when it catches one of the lamps, and glows in some colour otherwise.
        const flash = Math.max(0, Math.sin(mid * 3 + own * 9 + row)) ** 14;
        const shade = 0.22 + 0.5 * Math.max(0, Math.cos(mid + 0.6) * Math.cos((t0 + t1) / 2 + 0.7)) + 0.25 * own;
        const tint = colour(Math.floor(own * 5), beat).map((v) => Math.min(255, (v * 0.45 + 140) * shade + 255 * flash));
        c.fillStyle = css(tint, 1);
        c.beginPath();
        for (const [k, [a, t]] of [[a0, t0], [a1, t0], [a1, t1], [a0, t1]].entries()) {
          const [px, py] = [ball.x + R * Math.sin(a) * Math.cos(t), y + R * Math.sin(t)];
          if (k) c.lineTo(px, py);
          else c.moveTo(px, py);
        }
        c.fill();
      }
    }
  }

  function note({ x, y, turn, size, tint, double }, alpha) {
    c.save();
    c.translate(x, y);
    c.rotate(turn);
    c.scale(size, size);
    c.fillStyle = css(tint, alpha);
    c.beginPath();
    for (const dx of double ? [0, 15] : [0]) {
      c.ellipse(dx, 0, 6, 4.4, -0.35, 0, TAU);
      c.closePath();
      c.rect(dx + 3.6, -27, 2.2, 26);
    }
    c.fill();
    c.beginPath();
    if (double) {
      c.rect(3.6, -28, 17.2, 5);
    } else {
      c.moveTo(3.8, -28);
      c.quadraticCurveTo(6, -19, 13, -15);
      c.quadraticCurveTo(14, -11, 11.5, -7);
      c.quadraticCurveTo(12, -14, 3.8, -18);
    }
    c.fill();
    c.restore();
  }

  function burst() {
    for (const side of [0, 1]) {
      for (let i = 0; i < 70; i++) {
        const angle = -Math.PI / 2 + (side ? -1 : 1) * between(0.12, 0.75);
        const force = between(0.55, 1.15) * H * 1.35;
        confetti.push({ x: side * W, y: H * 0.96, vx: Math.cos(angle) * force, vy: Math.sin(angle) * force, turn: between(0, TAU), spin: between(-9, 9), flip: between(0, TAU), w: between(6, 11), tint: COLOURS[Math.floor(Math.random() * COLOURS.length)] });
      }
    }
  }

  function flying(dt) {
    for (const n of notes) {
      n.age += dt;
      n.y -= 85 * dt;
      n.x += Math.sin(n.age * 3 + n.phase) * 40 * dt;
      n.turn = 0.25 * Math.sin(n.age * 4 + n.phase);
      note(n, Math.min(1, n.age * 6) * Math.max(0, 1 - n.age / 2.6));
    }
    for (const p of confetti) {
      p.vy += H * 0.95 * dt;
      const drag = Math.exp(-1.5 * dt);
      p.vx *= drag;
      p.vy *= drag;
      p.x += p.vx * dt;
      p.y += p.vy * dt;
      p.turn += p.spin * dt;
      p.flip += 7 * dt;
      c.save();
      c.translate(p.x, p.y);
      c.rotate(p.turn);
      c.scale(1, Math.cos(p.flip));
      c.fillStyle = css(p.tint, 0.95);
      c.fillRect(-p.w / 2, -p.w / 3, p.w, p.w * 0.66);
      c.restore();
    }
    for (const list of [notes, confetti]) {
      for (let i = list.length; i--; ) if (list[i].age > 2.6 || list[i].y > H + 20) list.splice(i, 1);
    }
  }

  return {
    draw(beat, dt, singer) {
      shown += dt;
      if (Math.floor(beat) !== last && last != null) {
        const n = Math.floor(beat);
        notes.push({ x: singer.x + (n % 2 ? 50 : -50), y: singer.y - 10, age: 0, phase: between(0, TAU), turn: 0, size: between(0.9, 1.4), double: n % 3 === 0, tint: COLOURS[n % COLOURS.length] });
        if (n % PHRASE === 0 && !calm) burst();
      }
      last = Math.floor(beat);
      const spin = calm ? 0 : beat * 0.19;
      c.clearRect(0, 0, W, H);
      c.fillStyle = `rgba(5, 5, 14, ${0.96 * Math.min(1, shown / 0.12)})`;
      c.fillRect(0, 0, W, H);
      const drop = 1 - (1 - Math.min(1, shown / 0.7)) ** 3;
      c.globalCompositeOperation = 'lighter';
      c.globalAlpha = drop;
      beams(beat);
      sparkle(spin, beat);
      c.globalAlpha = 1;
      c.globalCompositeOperation = 'source-over';
      mirrorBall(-spin, beat, drop);
      flying(dt);
    },
    leave: () => canvas.remove(),
  };
}

export function party(s) {
  const { g } = s;
  let lamp;
  let show;
  let dark = false;
  let song = 0;
  let beat = 0;
  let danced = 0;
  let spot = null;
  let friends = [];
  const middle = () => ({ x: innerWidth / 2 - s.width() / 2, y: innerHeight * 0.6 });

  function step(lag) {
    const move = dance(beat, lag);
    return move.turns == null ? move : { ...move, ...s.turned(move.turns) };
  }

  function put(figure, move, dir, size) {
    figure.style.rotate = `${move.turn}deg`;
    figure.style.scale = `${dir * move.width * size} ${move.height * size}`;
  }

  // Two friends turn up after the first phrase and two more later on.
  function company(lead, dt) {
    while (friends.length < (beat < PHRASE ? 0 : beat < PHRASE * 4 ? 2 : 4)) {
      const el = s.add('goose booh dancer', s.ART.booh);
      s.gooseEl.before(el);
      friends.push({ el, x: spot.x });
    }
    friends.forEach((friend, i) => {
      const rank = 1 + (i >> 1);
      // Side by side they mostly mirror him, in a conga line they trail along behind.
      const side = i % 2 ? 1 : -1;
      const mirror = lead.line || lead.together ? 1 : side;
      const move = lead.line ? step(0.55 * (i + 1)) : lead;
      const x = spot.x + move.x + (lead.line ? 0 : side * rank * 165);
      friend.x += (x - friend.x) * (1 - Math.exp(-dt * 14));
      const { el } = friend;
      el.style.transform = `translate(${friend.x}px, ${spot.y + move.y - (lead.line ? 0 : rank * 26)}px)`;
      el.style.opacity = Math.min(1, (beat - (i < 2 ? PHRASE : PHRASE * 4)) / 2) * (rank > 1 ? 0.65 : 0.85);
      const figure = el.firstElementChild;
      s.showPose(figure, move.pose);
      put(figure, { ...move, turn: move.turn * mirror }, move.dir * mirror, SIZE * 0.86);
    });
  }

  let before = 0;
  function each() {
    const now = performance.now();
    const dt = Math.min(0.05, (now - before) / 1000);
    before = now;
    if (!show) return;
    danced += dt * 1000;
    beat = sound.beat() ?? beat + dt * BEATS_PER_SECOND;
    const move = step();
    const ease = 1 - Math.exp(-dt * 5);
    const goal = middle();
    spot.x += (goal.x - spot.x) * ease;
    spot.y += (goal.y - spot.y) * ease;
    spot.sway += (move.x - spot.sway) * (1 - Math.exp(-dt * 16));
    Object.assign(g, { x: spot.x + spot.sway, y: spot.y + move.y, dir: move.dir, pose: move.pose });
    put(s.art(), move, move.dir, SIZE);
    company(move, dt);
    show.draw(beat, dt, { x: g.x + s.width() / 2, y: g.y });
  }

  function turn(off) {
    if (dark === off) return;
    dark = off;
    lamp.classList.toggle('off', off);
    sound.play('tap');
    if (off) {
      // The switch may be flipped while he is still on his way to it.
      g.target = null;
      s.errand.next();
      spot = { x: g.x, y: g.y, sway: 0 };
      s.setAct('dance');
      show = room(s.stage, lamp);
      sound.strikeUp('polka', song);
    } else {
      stopDancing();
      // Nothing happened here, he has been hanging around like this all evening.
      g.dir = g.x + s.width() / 2 < innerWidth / 2 ? 1 : -1;
    }
  }

  function stopDancing() {
    if (!show) return;
    song = sound.silence(0.01);
    show.leave();
    show = null;
    friends.forEach(({ el }) => el.remove());
    friends = [];
    g.pose = null;
    s.art().style.rotate = '';
    s.showPose(s.art(), 'idle', true);
    s.setAct('idle');
  }

  s.perform(
    async (mine, { wait, walk }) => {
      const side = s.nearSide();
      const y = innerHeight * 0.4;
      lamp = s.add('lamp', LIGHT_SWITCH);
      lamp.style.left = `${side < 0 ? 26 : innerWidth - 90}px`;
      lamp.style.top = `${y}px`;
      lamp.classList.toggle('right', side > 0);
      s.gooseEl.before(lamp);
      lamp.firstChild.addEventListener('click', () => turn(!dark));
      mine.each = each;
      const reach = { x: side < 0 ? 92 : innerWidth - 92 - s.width(), y: y - 14 };

      const flick = async () => {
        await walk(reach.x, reach.y);
        g.dir = side;
        g.pose = 'knock1';
        await wait(220);
        g.pose = 'knock2';
        await wait(120);
        turn(true);
      };

      await flick();
      // He cannot help himself and is back at the switch two or three times before he behaves.
      for (let relapses = 2 + Math.round(Math.random()); ; relapses--) {
        while (dark && danced < STAMINA) await wait(30);
        const tired = dark;
        if (tired) turn(false);
        await wait(INNOCENCE);
        if (tired || (relapses <= 0 && !dark)) {
          s.shout(s.deal(tired ? 'partied' : 'innocent'), { ms: 2600 });
          break;
        }
        mine.pace = 2200;
        if (!dark) await flick();
      }
      await wait(2600);
    },
    () => {
      stopDancing();
      g.pose = null;
      lamp?.classList.add('leaving');
      lamp?.addEventListener('transitionend', () => lamp.remove());
    },
  );
}
