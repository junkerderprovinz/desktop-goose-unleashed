// Toys to play with and the small things that make her feel at home: crumbs, a ball, a laser dot, a cage,
// a rubber duck, a puddle, hats, a name tag, a step counter and a knock on the glass when nobody moves.
import * as sound from './sound.js';
import { t } from './i18n.js';
import { settings } from './store.js';
import { ARROW, EGG } from './things.js';

const between = (lo, hi) => lo + Math.random() * Math.max(0, hi - lo);

// Top of her head in every frame of the sheet, [x, y, tilt] in the 138 × 150 cell, by row and column.
const HEADS = [
  [[71.5, 7, 1], [71.5, 10], [70.5, 7.5], [68, 5.5], [66.5, 6], [65.5, 8], [67, 6.5], [69.5, 6]],
  [[110, 55, 36], [110, 58, 36], [109.5, 54.5, 35], [107.5, 51.5, 35], [107, 51.5, 35], [106.5, 53.5, 35], [107, 52.5, 35], [108.5, 53, 35]],
  [[69.5, 4, 2], [68.5, 4.5], [71, 4], [121.5, 53.5, 73], [123.5, 104, 79], [106.5, 15.5, 25], [106, 15.5, 25], [77, 6, 27]],
  [[78, 5.5, 25], [79, 8.5, 25], [77.5, 6, 25], [75, 4.5, 25], [74, 5, 25], [72.5, 6.5, 25], [74, 5, 25], [77, 5, 25]],
  [[42, 43, -17], [105, 64, 31], [106, 69], [61.5, 69.5, -8], [86, 28, 43], [56, 25], [56, 25], [56, 25]],
  [[69.3, 3.9, 2], [68.6, 3.6, 2], [67.4, 3.2, 0], [65.8, 2.7, -1], [64.0, 2.2, -3], [61.8, 1.7, -5], [59.4, 1.3, -6], [56.6, 1.0, -9]],
  [[53.8, 0.9, -11], [50.8, 1.1, -13], [47.8, 1.4, -16], [44.7, 1.9, -18], [41.8, 2.8, -21], [38.9, 3.9, -23], [36.2, 5.1, -26], [33.7, 6.4, -28]],
  [[31.5, 8.0, -29], [29.6, 9.4, -32], [27.9, 10.9, -34], [26.5, 12.3, -35], [25.4, 13.3, -37], [24.7, 14.3, -37], [24.2, 14.8, -38], [24.0, 15.0, -38]],
  [[33.9, 7.1, -30], [52.4, -1.0, -18], [76.7, -1.8, -1], [95.9, 6.0, 14], [104.0, 12.6, 22], [106.5, 15.5, 24], [105.8, 15.0, 25], [104.0, 13.8, 23]],
  [[101.1, 12.0, 21], [97.2, 10.1, 18], [92.6, 8.2, 15], [87.5, 6.5, 12], [82.3, 5.3, 9], [77.3, 4.5, 6], [73.3, 4.2, 4], [70.5, 4.0, 3]],
];
// The same for Sir Booh in his 80 × 112 box, by picture.
const GHOST_HEADS = { idle: [40.5, 17.5, 35], back: [35.5, 19.5, 25], blink: [41.5, 17.5, 35], wave: [40.5, 17.5, 35], boo: [43, 17, 40], giggle: [41, 19, 36], fly1: [60.5, 19, 16], fly2: [60.5, 19.5, 13], angry: [50, 18.5, 15], carry: [25, 22, -9], held1: [41, 18.5, 35], held2: [41.5, 18.5, 35], knock1: [29.5, 22.5, 35], knock2: [31.5, 22.5, 35], front: [42, 17, 35], side: [40, 17, 35], rear: [36.5, 19, 25] };
// Hats with a front and a back need a drawing of their own where he looks ahead or walks away.
const SIDED = new Set(['santa', 'pumpkin', 'pickelhaube']);
const GHOST_VIEWS = { back: 'back-', rear: 'back-', fly1: 'fly-', fly2: 'fly-', angry: 'fly-', carry: 'fly-' };

// Where her beak is when she pecks at the floor, so food ends up right under it.
const BEAK = { x: 116, y: 138 };
// When the knuckles land in sounds/knock.mp3.
const KNOCKS = [0, 271, 543];
const APPROACH_MS = 1800;
// Walked pixels per millisecond on the way to the glass: about three strides.
const APPROACH_PACE = 0.09;
// Her crown when she faces the screen, upright and leaning in.
const FRONT_HEADS = { front: [68, 2.5, 21], knocking: [65, 62, 21] };
// Her crown while she walks towards you (the first four) or away from you.
const TURN_HEADS = [[53.5, 12.5, 22], [53.5, 8.5, 21], [54, 11, 21], [54.5, 9.5, 21], [54, 11.5, 22], [53, 10, 22], [52.5, 9.5, 21], [53.5, 13, 21]];
const PX_PER_METRE = 3780;
const SLEEPY_MS = 10 * 60_000;
const STEPS = 'goose-steps';

export function toys(s) {
  const { g, stage, pointer, perform, add, fadeLater } = s;

  const floor = () => innerHeight - 60;
  const clamp = s.clamp;

  // Something round enough to roll: it slows down on the floor and bounces off the edges of the screen.
  function roller(el) {
    const body = { el, x: el.offsetLeft, y: el.offsetTop, vx: 0, vy: 0, turn: 0 };
    const step = (now, dt) => {
      if (!el.isConnected) return s.everyFrame.delete(step);
      if (s.dragging() === el) {
        Object.assign(body, { x: el.offsetLeft, y: el.offsetTop, vx: 0, vy: 0 });
        return;
      }
      const [w, h] = [el.offsetWidth, el.offsetHeight];
      body.x += body.vx * dt;
      body.y += body.vy * dt;
      const drag = Math.max(0, 1 - 1.4 * dt);
      body.vx *= drag;
      body.vy *= drag;
      if (body.x < 0 || body.x > innerWidth - w) {
        body.x = clamp(body.x, 0, innerWidth - w);
        if (Math.abs(body.vx) > 80) sound.thump(0.4);
        body.vx *= -0.7;
      }
      if (body.y < 40 || body.y > floor() - h) {
        body.y = clamp(body.y, 40, floor() - h);
        body.vy *= -0.7;
      }
      body.turn += (body.vx * dt) / (w / 2);
      el.style.left = `${body.x}px`;
      el.style.top = `${body.y}px`;
      el.style.rotate = `${body.turn}rad`;
    };
    s.everyFrame.add(step);
    body.still = () => Math.hypot(body.vx, body.vy) < 25;
    return body;
  }

  // Kicks a rolling thing a few times, always towards the middle of the screen.
  async function play(body, kicks, { wait, walk }) {
    for (let kick = 0; kick < kicks; kick++) {
      while (!body.still()) await wait(150);
      const [w, h] = [body.el.offsetWidth, body.el.offsetHeight];
      const dir = body.x + w / 2 < innerWidth / 2 ? 1 : -1;
      // Her front foot reaches about 100 pixels into the frame, so she stops just short of the ball.
      await walk(dir > 0 ? body.x - 96 : body.x + w - 20, clamp(body.y + h - s.height() + 10, 20, floor() - s.height()));
      g.dir = dir;
      s.setAct('honk', 350);
      body.vx = dir * between(480, 780);
      body.vy = between(-180, 180);
      sound.thump();
      await wait(450);
    }
  }

  function ball() {
    let toy;
    perform(
      async (mine, moves) => {
        const el = s.litter('ball', '<img src="props/ball.webp" alt="">');
        s.gooseEl.before(el);
        const side = s.nearSide();
        el.style.left = `${side < 0 ? -60 : innerWidth}px`;
        el.style.top = `${clamp(g.y + s.height() - 60, 60, floor() - 60)}px`;
        toy = roller(el);
        toy.vx = -side * 560;
        await moves.wait(900);
        await play(toy, 4, moves);
        s.shout(s.deal('balls'), { ms: 2400 });
      },
      () => toy && fadeLater(toy.el, 60_000),
    );
  }

  function eggball() {
    perform(async (mine, moves) => {
      let egg = stage.querySelector('.thing.egg');
      if (!egg) {
        s.setAct('lay', 1100);
        await moves.wait(1100);
        egg = s.litter('egg', EGG);
        egg.style.left = `${s.across(s.width() * 0.25)}px`;
        egg.style.top = `${g.y + s.height() - 36}px`;
        s.gooseEl.before(egg);
        sound.play('egg');
        await moves.wait(600);
      }
      await play(roller(egg), 3, moves);
      s.shout(s.deal('eggballs'), { ms: 2400 });
    });
  }

  // Bread crumbs around the pointer. She eats every one of them and is in no mood for nonsense afterwards.
  async function crumbs() {
    await s.locatePointer();
    const [cx, cy] = [clamp(pointer.x, 80, innerWidth - 80), clamp(pointer.y, 140, floor() - 20)];
    const left = Array.from({ length: 7 }, () => {
      const el = add('crumb');
      el.style.translate = `${clamp(cx + between(-140, 140), 20, innerWidth - 20)}px ${clamp(cy + between(-50, 50), 120, floor() - 10)}px`;
      el.style.rotate = `${between(0, 360)}deg`;
      el.style.scale = between(0.7, 1.3).toFixed(2);
      return el;
    });
    sound.play('paper', 0.4);
    if (g.who !== 'goose') return left.forEach((el) => fadeLater(el, 20_000));
    perform(
      async (mine, { wait, walk }) => {
        while (left.length) {
          const spot = (el) => el.style.translate.split(' ').map(parseFloat);
          left.sort((a, b) => Math.hypot(spot(a)[0] - g.x - BEAK.x, spot(a)[1] - g.y - BEAK.y) - Math.hypot(spot(b)[0] - g.x - BEAK.x, spot(b)[1] - g.y - BEAK.y));
          const el = left.shift();
          const [x, y] = spot(el);
          const dir = x > g.x + s.width() / 2 ? 1 : -1;
          await walk(dir > 0 ? x - BEAK.x : x - s.width() + BEAK.x, y - BEAK.y);
          g.dir = dir;
          s.setAct('reach', 520);
          await wait(300);
          el.remove();
          await wait(250);
        }
        s.shout(s.deal('crumbs'), { ms: 2400 });
      },
      () => {
        left.forEach((el) => el.remove());
        g.pause = 60_000;
      },
    );
  }

  const LASER_MS = 20_000;

  function laser() {
    const dot = add('laser');
    perform(
      async (mine, { wait }) => {
        mine.pace = g.who === 'goose' ? 340 : 300;
        const until = performance.now() + LASER_MS;
        while (performance.now() < until) {
          await s.locatePointer();
          dot.style.translate = `${pointer.x}px ${pointer.y}px`;
          const b = s.beak();
          const [dx, dy] = [pointer.x - b.x, pointer.y - b.y];
          if (Math.hypot(dx, dy) < 18) {
            g.target = null;
            s.setAct(g.who === 'goose' ? 'snap' : 'giggle', 400);
            if (g.who === 'goose') sound.play('snap', 0.7);
            await wait(450);
          } else g.target = { x: clamp(g.x + dx, -20, innerWidth - s.width() + 20), y: clamp(g.y + dy, 0, floor() - s.height() + 30) };
          await wait(90);
        }
        g.target = null;
        s.shout(s.deal('lasers'), { ms: 2400 });
      },
      () => dot.remove(),
    );
  }

  const CAGE_MS = 60_000;

  function cage() {
    let el;
    perform(
      async (mine, { wait }) => {
        g.target = null;
        // Her feet stand on the floor of the cage: the floor and the back bars go behind her, the front bars in front.
        const back = s.thing('cage', '<img src="props/cage-back.webp" alt="">');
        el = s.thing('cage', '<img src="props/cage-front.webp" alt="">');
        for (const part of [back, el]) {
          part.style.left = `${s.artLeft() + s.width() * 0.45 - 100}px`;
          part.style.top = `${g.y + 145 - 273}px`;
          part.addEventListener('click', () => (mine.free = true));
        }
        s.gooseEl.before(back);
        stage.append(el);
        el.back = back;
        sound.play('scrape', 0.6);
        await wait(500);
        s.shout(s.deal('cages'), { ms: 2600 });
        const until = performance.now() + CAGE_MS;
        while (!mine.free && performance.now() < until) {
          await wait(between(5000, 8000));
          if (mine.free) break;
          // She turns her back on whoever locked her in.
          g.dir = g.x + s.width() / 2 < innerWidth / 2 ? -1 : 1;
          if (Math.random() < 0.5) s.honk();
          else s.shout(s.deal('cages'), { ms: 2400 });
        }
        el.back.remove();
        el.remove();
        s.startle();
        s.shout(s.deal('freed'), { ms: 2400 });
        await wait(1500);
      },
      () => {
        el?.back.remove();
        el?.remove();
      },
    );
  }

  // Squeezing her duck is asking for trouble.
  function jealous(duck) {
    sound.rubber();
    if (g.who !== 'goose') return;
    perform(async (mine, { wait, walk }) => {
      mine.pace = 260;
      const x = duck.offsetLeft;
      await walk(x > g.x ? x - s.width() + 20 : x + duck.offsetWidth - 20, clamp(duck.offsetTop + duck.offsetHeight - s.height() + 6, 20, floor() - s.height()));
      g.dir = x > g.x ? 1 : -1;
      sound.play('hiss');
      s.setAct('honk', 900);
      s.shout(s.deal('jealous'), { ms: 2400, voice: false });
      await wait(2400);
    });
  }

  function puddle() {
    let pool;
    perform(
      async (mine, { wait, walk }) => {
        const [w, h] = [260, 116];
        const x = clamp(g.x + s.width() / 2 + s.nearSide() * -between(120, 220) - w / 2, 20, innerWidth - w - 20);
        const y = clamp(g.y + s.height() - h / 2 + between(-30, 30), 140, floor() - h);
        pool = add('puddle', '<img src="props/puddle.webp" alt="">');
        pool.style.translate = `${x}px ${y}px`;
        s.gooseEl.before(pool);
        await wait(700);
        const waterline = y + h * 0.55 - s.height() + 8;
        const [near, far] = g.x < x ? [x - 30, x + w - s.width() - 10] : [x + w - s.width() + 10, x - 30];
        await walk(near, waterline);
        s.gooseEl.classList.add('swimming');
        sound.splash();
        mine.pace = 45;
        await walk(far, waterline);
        await walk((near + far) / 2, waterline);
        mine.pace = 0;
        s.gooseEl.classList.remove('swimming');
        sound.splash();
        await walk(g.x + (g.dir > 0 ? 1 : -1) * 40, y + h + 10 - s.height());
        s.setAct('shake');
        sound.play('wings', 0.6);
        for (let i = 0; i < 14; i++) drop();
        await wait(1500);
        s.setAct('idle');
        s.shout(s.deal('puddles'), { ms: 2400 });
      },
      () => {
        s.gooseEl.classList.remove('swimming');
        if (pool) fadeLater(pool, 3000);
      },
    );
  }

  function drop() {
    const el = add('drop');
    el.style.translate = `${s.across(between(30, 110))}px ${g.y + between(30, 100)}px`;
    el.style.setProperty('--fly', `${between(-70, 70).toFixed(0)}px`);
    el.style.setProperty('--rise', `${between(-70, -20).toFixed(0)}px`);
    el.addEventListener('animationend', () => el.remove());
  }

  // She sits on the pointer until it hatches, and the little one runs off as fast as it can.
  function brood() {
    perform(async (mine, { wait, walk }) => {
      await s.locatePointer();
      const [px, py] = [clamp(pointer.x, 70, innerWidth - 70), clamp(pointer.y, 130, floor() - 10)];
      await walk(px - 60, py - 122);
      s.gooseEl.classList.add('brooding');
      s.setAct('sleep');
      const hearts = add('hearts', '<i>♥</i><i>♥</i><i>♥</i>');
      hearts.style.translate = `${px}px ${py - 120}px`;
      await wait(6500);
      hearts.remove();
      s.gooseEl.classList.remove('brooding');
      s.setAct('idle');
      s.startle();
      const chick = add('hatchling', `<span class="shell">${EGG}</span><span class="little">${ARROW}</span>`);
      chick.style.translate = `${px - 14}px ${py - 20}px`;
      chick.style.setProperty('--run', `${(px < innerWidth / 2 ? -1 : 1) * innerWidth}px`);
      chick.addEventListener('animationend', (e) => e.target === chick.lastChild && chick.remove());
      await wait(1200);
      s.shout(s.deal('broods'), { ms: 2600 });
      await wait(1200);
    }, () => s.gooseEl.classList.remove('brooding'));
  }

  // How far she has walked on the screen today, counted along the way and reported once in the evening.
  const today = () => new Date().toDateString();
  let steps = JSON.parse(localStorage.getItem(STEPS)) ?? {};
  if (steps.day !== today()) steps = { day: today(), px: 0, told: false };
  let last = { x: g.x, y: g.y, saved: 0 };
  let still = { x: pointer.x, y: pointer.y, since: performance.now(), knocked: false, polled: 0 };

  function count(now) {
    if (steps.day !== today()) steps = { day: today(), px: 0, told: false };
    if (g.act === 'walk') steps.px += Math.hypot(g.x - last.x, g.y - last.y);
    Object.assign(last, { x: g.x, y: g.y });
    if (now - last.saved > 10_000) {
      last.saved = now;
      localStorage.setItem(STEPS, JSON.stringify(steps));
    }
    if (!settings.steps || steps.told || new Date().getHours() < 19 || s.busy() || !s.quietBubble()) return;
    steps.told = true;
    const metres = Math.round(steps.px / PX_PER_METRE);
    s.shout(t(metres >= 1000 ? 'stepsKm' : 'stepsM', { n: metres >= 1000 ? (metres / 1000).toLocaleString(document.documentElement.lang, { maximumFractionDigits: 1 }) : metres }), { ms: 4200 });
  }

  // Nobody has moved the pointer for a long time, so she comes up close and knocks on the glass.
  function watch(now) {
    if (now - still.polled > 15_000) {
      still.polled = now;
      s.locatePointer();
    }
    if (pointer.x !== still.x || pointer.y !== still.y) Object.assign(still, { x: pointer.x, y: pointer.y, since: now, knocked: false });
    if (!settings.sleepy || still.knocked || now - still.since < SLEEPY_MS || s.busy() || !s.quietBubble()) return;
    still.knocked = true;
    perform(async (mine, { wait, walk }) => {
      await walk(innerWidth / 2 - s.width() / 2, innerHeight / 2 - s.height() / 2);
      g.dir = 1;
      g.knocking = true;
      // Walking up to the glass she grows slowly at first and fastest just before she arrives, and on the way back the other way round.
      const stride = async (way) => {
        g.approaching = way;
        s.gooseEl.classList.add('approaching');
        const start = performance.now();
        for (let k = 0, was = start; k < 1; await wait(16)) {
          const now = performance.now();
          k = Math.min(1, (now - start) / APPROACH_MS);
          g.size = 1 + 1.6 * (way === 'toward' ? k * k : (1 - k) ** 2);
          g.walked += (now - was) * APPROACH_PACE;
          was = now;
        }
        g.approaching = null;
        s.gooseEl.classList.remove('approaching');
      };
      await stride('toward');
      s.gooseEl.classList.add('front');
      await wait(300);
      sound.knock();
      for (const at of KNOCKS) setTimeout(s.lunge, at);
      stage.classList.add('knocked');
      s.shout(s.deal('sleepy'), { ms: 3000, voice: false });
      await wait(3000);
      stage.classList.remove('knocked');
      s.gooseEl.classList.remove('front');
      g.knocking = false;
      await stride('away');
    }, () => {
      g.size = 1;
      g.knocking = false;
      g.approaching = null;
      s.gooseEl.classList.remove('front', 'approaching');
    });
  }

  function hat() {
    if (settings.specialDays) {
      const d = new Date();
      const day = (d.getMonth() + 1) * 100 + d.getDate();
      if (day >= 1224 && day <= 1226) return 'santa';
      if (day === 1031) return 'pumpkin';
      if (d.getDay() === 5 && d.getHours() >= 14) return 'party';
    }
    return settings.hats?.[g.who] ?? 'none';
  }

  // On St Martin's Day a goose has every reason to keep out of sight.
  const martinmas = () => settings.specialDays && new Date().getMonth() === 10 && new Date().getDate() === 11;

  // Puts a hat on a figure at the crown of the frame it shows, or takes it off again.
  function wear(art, wanted, [x, y, tilt = 0]) {
    let el = art.querySelector(':scope > .hat');
    art.classList.toggle('hatted', wanted !== 'none');
    if (wanted === 'none') return el?.remove();
    if (!el) {
      el = document.createElement('img');
      el.className = 'hat';
      el.alt = '';
      art.append(el);
    }
    const file = hatFile(art, wanted);
    if (el.dataset.file !== file) {
      el.dataset.hat = wanted;
      el.dataset.file = file;
      el.src = `props/hats/${file}.webp`;
    }
    el.style.translate = `${x}px ${y}px`;
    el.style.setProperty('--tilt', `${tilt}deg`);
  }

  // A hat looks different from the front and from behind, so each view has its own drawing.
  function hatFile(art, wanted) {
    if (art.classList.contains('ghost')) return `booh-${SIDED.has(wanted) ? (GHOST_VIEWS[art.dataset.pose] ?? '') : ''}${wanted}`;
    if (g.turn >= 4) return `goose-back-${wanted}`;
    if (s.gooseEl.classList.contains('knocking')) return `goose-knock-${wanted}`;
    if (g.turn != null || s.gooseEl.classList.contains('front')) return `goose-front-${wanted}`;
    return `goose-${wanted}`;
  }

  function crown(art) {
    if (g.who === 'booh') return GHOST_HEADS[art.dataset.pose ?? 'idle'] ?? GHOST_HEADS.idle;
    if (g.turn != null) return TURN_HEADS[g.turn];
    if (s.gooseEl.classList.contains('front')) return FRONT_HEADS[s.gooseEl.classList.contains('knocking') ? 'knocking' : 'front'];
    return HEADS[g.row]?.[g.col] ?? HEADS[2][0];
  }

  function dress() {
    const art = s.art();
    wear(art, g.helmet ? 'pickelhaube' : g.armoured ? 'none' : hat(), crown(art));
  }

  s.helmet = (art, col, row) => wear(art, 'pickelhaube', HEADS[row][col]);

  s.everyFrame.add((now) => {
    dress();
    count(now);
    watch(now);
  });

  return {
    pranks: { ball, eggball, puddle, brood, duck: () => s.fetchFromOutside(() => s.litter('duck', '<img src="props/duck.webp" alt="">')), newspaper: () => s.fetchFromOutside(makePaper) },
    toys: { crumbs, laser, ball, cage },
    jealous,
    // Where she likes to stand when she has a choice, or nothing if anywhere will do.
    hideout: () => (martinmas() ? { x: s.nearSide() < 0 ? -s.width() * 0.55 : innerWidth - s.width() * 0.45, y: g.y } : null),
  };

  function makePaper() {
    const [headline, line] = s.deal('headlines');
    const el = s.litter('scrap paper', `<header></header><h3></h3><p></p>`);
    el.querySelector('header').textContent = t('masthead');
    el.querySelector('h3').textContent = headline;
    el.querySelector('p').textContent = line;
    return el;
  }
}
