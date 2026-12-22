// The longer pranks. `s` is what app.js shares: the helper, the stage and the things it can do there.
import * as sound from './sound.js';
import { t } from './i18n.js';
import { nameOf } from './store.js';

const pick = (list) => list[Math.floor(Math.random() * list.length)];
const between = (lo, hi) => lo + Math.random() * Math.max(0, hi - lo);

const polygon = (points) => (a) => {
  const f = (a / (Math.PI * 2)) * (points.length - 1);
  const i = Math.min(Math.floor(f), points.length - 2);
  const k = f - i;
  return [points[i][0] + (points[i + 1][0] - points[i][0]) * k, points[i][1] + (points[i + 1][1] - points[i][1]) * k];
};
const polar = (r) => (a) => [r(a) * Math.cos(a), r(a) * Math.sin(a)];

const SHAPES = {
  flower: polar((a) => 0.55 + 0.45 * Math.cos(5 * a)),
  sun: polar((a) => 0.8 + 0.2 * Math.cos(12 * a)),
  house: polygon([[-0.8, 1], [-0.8, -0.1], [0, -0.9], [0.8, -0.1], [0.8, 1], [-0.8, 1]]),
  pentagram: polygon(Array.from({ length: 6 }, (_, k) => [Math.cos(-Math.PI / 2 + k * 0.8 * Math.PI), Math.sin(-Math.PI / 2 + k * 0.8 * Math.PI)])),
  heart: (a) => [16 * Math.sin(a) ** 3 / 17, -(13 * Math.cos(a) - 5 * Math.cos(2 * a) - 2 * Math.cos(3 * a) - Math.cos(4 * a)) / 17],
  fish: (a) => [Math.cos(a) - Math.sin(a) ** 2 / Math.SQRT2, Math.cos(a) * Math.sin(a) * 1.3],
  spiral: (a) => [Math.cos(a * 3) * (a / 6.3), Math.sin(a * 3) * (a / 6.3)],
  star: (a) => {
    const i = Math.round((a / (Math.PI * 2)) * 10);
    const r = i % 2 ? 0.42 : 1;
    return [r * Math.sin((i * Math.PI) / 5), -r * Math.cos((i * Math.PI) / 5)];
  },
};

export function nonsense(s) {
  const { g, stage, pointer } = s;

  // Runs a script that ends where it stands as soon as something interrupts the helper.
  async function perform(script, cleanUp = () => {}) {
    if (s.busy()) return;
    const mine = { next() {}, abort: cleanUp };
    s.errand = mine;
    const wait = (ms) => new Promise((go) => setTimeout(() => s.errand === mine && go(), ms));
    const walk = (x, y) => new Promise((go) => {
      mine.next = go;
      g.target = { x, y };
    });
    await script(mine, { wait, walk });
    cleanUp();
    s.errand = null;
    g.pause = 2500;
  }

  function add(className, html = '') {
    const el = document.createElement('div');
    el.className = className;
    el.innerHTML = html;
    stage.append(el);
    return el;
  }

  function fadeLater(el, ms) {
    setTimeout(() => el.classList.add('fading'), ms);
    el.addEventListener('transitionend', () => el.remove());
  }

  Object.assign(s, { perform, add, fadeLater });

  const PLUMES = 16;

  function feather() {
    perform(
      async (mine, { wait }) => {
        s.setAct('shake');
        sound.play('wings', 0.6);
        for (let i = 0; i < PLUMES; i++) {
          plume();
          await wait(70);
        }
        await wait(400);
        s.setAct('idle');
        await wait(1400);
        s.shout(s.deal('feathers'), { ms: 2200 });
      },
      () => g.act === 'shake' && s.setAct('idle'),
    );
  }

  function plume() {
    const el = add('plume', '<img src="props/feather.webp" alt="">');
    s.gooseEl.before(el);
    const y = g.y + between(30, 95);
    el.style.translate = `${s.across(between(25, 115))}px ${y}px`;
    el.style.width = `${between(14, 26)}px`;
    el.style.setProperty('--fall', `${g.y + s.height() - between(6, 24) - y}px`);
    el.style.setProperty('--drift', `${between(-70, 70)}px`);
    el.style.setProperty('--spin', `${between(-170, 170)}deg`);
    el.style.animationDuration = `${between(1.8, 3.2)}s`;
    fadeLater(el, 20_000);
  }

  function nap() {
    let zzz;
    perform(
      async (mine, { wait }) => {
        s.setAct('sleep');
        zzz = add('zzz', '<i>z</i><i>z</i><i>Z</i>');
        zzz.style.translate = `${s.across(88)}px ${g.y + 62}px`;
        sound.loop('snore', 0.7, 0.3);
        await wait(9000);
        sound.loop('snore', 0);
        s.startle();
        s.shout(s.deal('naps'), { ms: 2400 });
      },
      () => {
        sound.loop('snore', 0);
        zzz.remove();
        if (g.act === 'sleep') s.setAct('idle');
      },
    );
  }

  // The goslings race around their mother, peep and hop, and run off when she has had enough.
  const FAMILY_MS = 45_000;
  const STEPS = [0, 1, 2, 1];
  const CHICK = { w: 52, h: 50 };
  let family = null;

  function goslings() {
    if (family) return;
    perform(async (mine, { walk }) => {
      const side = s.nearSide();
      const out = s.beyond(side);
      await walk(out.x, out.y);
      hatch();
      const back = s.wayBackIn(side);
      await walk(back.x, back.y);
    });
  }

  function hatch() {
    const frames = [1, 2, 3, 4].map((n) => `<img src="props/chick${n}.webp" alt="">`).join('');
    const chicks = [0, 1, 2, 3].map((i) => ({
      el: add('gosling', frames),
      x: g.x + s.width() / 2,
      y: g.y + s.height() - CHICK.h,
      a: (i * Math.PI) / 2,
      r: between(60, 115),
      v: between(2.2, 3.8) * pick([1, -1]),
      dir: 1,
      run: 0,
      hop: 0,
    }));
    const until = performance.now() + FAMILY_MS;
    family = (now, dt) => {
      const cx = g.x + s.width() / 2 - CHICK.w / 2;
      const feet = g.y + s.height() - CHICK.h;
      for (const c of chicks) {
        let tx;
        let ty;
        if (now > until) {
          c.side ??= c.x < innerWidth / 2 ? -1 : 1;
          [tx, ty] = [c.x + c.side * 400, c.y];
        } else {
          if (Math.random() < dt * 0.7) c.v = between(2, 4.4) * (Math.random() < 0.35 ? -Math.sign(c.v) : Math.sign(c.v));
          if (Math.random() < dt * 0.5) c.r = between(55, 125);
          if (!c.hop && Math.random() < dt * 0.45) c.hop = now;
          c.a += c.v * dt;
          [tx, ty] = [cx + Math.cos(c.a) * c.r * 1.25, feet + Math.sin(c.a) * c.r * 0.4];
        }
        const dx = tx - c.x;
        const dy = ty - c.y;
        const d = Math.hypot(dx, dy);
        const stride = Math.min(d, 280 * dt);
        if (d > 0.5) {
          c.x += (dx / d) * stride;
          c.y += (dy / d) * stride;
          if (Math.abs(dx) > 1) c.dir = Math.sign(dx);
        }
        c.run += stride;
        const hopping = c.hop && now - c.hop < 380;
        if (!hopping) c.hop = 0;
        const lift = hopping ? Math.sin(((now - c.hop) / 380) * Math.PI) * 22 : 0;
        c.el.dataset.f = hopping ? 3 : STEPS[Math.floor(c.run / 11) % 4];
        c.el.style.translate = `${c.x}px ${c.y - lift}px`;
        c.el.style.scale = `${c.dir} 1`;
        const behind = c.y < feet;
        if (behind !== c.behind) {
          c.behind = behind;
          if (behind) s.gooseEl.before(c.el);
          else s.gooseEl.after(c.el);
        }
      }
      if (now < until && Math.random() < dt * 2.2) sound.peep();
      if (chicks.every((c) => c.side && (c.x < -80 || c.x > innerWidth + 20))) {
        chicks.forEach((c) => c.el.remove());
        s.everyFrame.delete(family);
        family = null;
      }
    };
    s.everyFrame.add(family);
  }

  function flock() {
    if (stage.querySelector('.flock')) return;
    const spots = [[4, 2], [3, 1], [3, 3], [2, 0], [2, 4]];
    const bird = ([x, y]) =>
      `<div class="bird" style="left:${x * 92}px;top:${y * 52}px;--bob:${between(8, 20).toFixed(0)}px;--drift:${between(-14, 14).toFixed(0)}px;animation-duration:${between(1.1, 1.9).toFixed(2)}s;animation-delay:-${between(0, 1.5).toFixed(2)}s">` +
      `<div class="sprite flying" style="animation-duration:${between(0.38, 0.6).toFixed(2)}s;animation-delay:-${between(0, 0.5).toFixed(2)}s"></div></div>`;
    const el = add('flock', spots.map(bird).join(''));
    el.style.setProperty('--way', pick([1, -1]));
    el.addEventListener('animationend', (e) => e.target === el && el.remove());
    sound.play('flock');
    setTimeout(() => {
      if (s.busy()) return;
      s.honk();
      s.shout(s.deal('flocks'), { ms: 2400 });
    }, 2600);
  }

  function ceiling() {
    const side = s.nearSide();
    perform(
      async (mine, { wait, walk }) => {
        const out = s.beyond(side);
        await walk(out.x, out.y);
        g.hanging = true;
        g.y = -s.height() - 5;
        await walk(innerWidth / 2 - 70, g.y);
        s.shout(s.deal('ceilings'), { ms: 2600 });
        await wait(3000);
        await walk(s.beyond(-side).x, g.y);
        g.hanging = false;
        g.y = innerHeight * 0.4;
        const back = s.wayBackIn(-side);
        await walk(back.x, back.y);
      },
      () => {
        if (g.hanging) g.y = 40;
        g.hanging = false;
      },
    );
  }

  // A window with a question. One of its buttons would rather not be pressed.
  const PATIENCE = 4;

  function dialog() {
    if (stage.querySelector('.dialog')) return;
    const [question, yes, no, reply, food] = s.deal(g.who === 'goose' ? 'dialogs' : 'dialogsBooh');
    const el = s.litter('scrap dialog', '<header></header><p></p><div class="choices"><button type="button"></button><button type="button"></button></div>');
    el.querySelector('header').textContent = nameOf(g.who);
    el.querySelector('p').textContent = question;
    const [agree, refuse] = el.querySelectorAll('.choices button');
    agree.textContent = yes;
    refuse.textContent = no;
    const accept = () => {
      el.remove();
      if (food) feed(food, reply);
      else if (!s.isOpen()) s.shout(reply, { ms: 2600 });
    };
    let tries = 0;
    const flee = () => {
      if (tries >= PATIENCE) return;
      tries++;
      if (g.who === 'booh') sound.play('cackle');
      refuse.dataset.spot = tries;
      if (tries === PATIENCE) refuse.textContent = yes;
    };
    agree.addEventListener('click', accept);
    refuse.addEventListener('pointerenter', flee);
    refuse.addEventListener('click', () => (tries < PATIENCE ? flee() : accept()));
    stage.append(el);
    s.putDown(el, between(40, innerWidth - 380), between(60, innerHeight - 320));
    el.style.rotate = '';
    sound.play('ask');
  }

  const BEAK = { x: 116, y: 138 };
  const BITES = 3;

  function feed(kind, reply) {
    const pile = add(`food ${kind}`, [1, 2, 3].map((n) => `<img src="props/${kind}${n}.webp" alt="">`).join(''));
    pile.dataset.f = 0;
    s.gooseEl.before(pile);
    const x = s.clamp(g.x + s.width() / 2 + pick([-1, 1]) * between(150, 260), 40, innerWidth - 120);
    const y = s.clamp(g.y + s.height() - 40 + between(-40, 40), 120, innerHeight - 140);
    pile.style.translate = `${x}px ${y}px`;
    if (s.busy()) return fadeLater(pile, 15_000);
    perform(
      async (mine, { wait, walk }) => {
        await wait(500);
        const middle = x + pile.offsetWidth / 2;
        const dir = middle > g.x + s.width() / 2 ? 1 : -1;
        await walk(dir > 0 ? middle - BEAK.x : middle - s.width() + BEAK.x, y + pile.offsetHeight * 0.6 - BEAK.y);
        g.dir = dir;
        for (let bite = 1; bite <= BITES; bite++) {
          s.setAct('peck');
          await wait(1300);
          pile.dataset.f = Math.min(bite, 2);
        }
        s.setAct('idle');
        s.shout(reply, { ms: 2600 });
      },
      () => fadeLater(pile, 0),
    );
  }

  function snapshot() {
    const goose = g.who === 'goose';
    // Ghosts do not show up in photographs.
    const shot = goose ? `<div class="sprite ${pick(['honk', 'blink', 'hiss', 'sleep'])}"></div>` : '';
    const el = s.litter('scrap photo', `<div class="shot"><div>${shot}</div></div><p></p>`);
    el.querySelector('p').textContent = s.deal(goose ? 'photos' : 'photosBooh');
    return el;
  }

  // Every other picture was taken somewhere off the screen and gets dragged in.
  function photo() {
    if (s.busy() || s.cluttered()) return;
    if (Math.random() < 0.5) return s.fetchFromOutside(snapshot);
    add('flash').addEventListener('animationend', (e) => e.target.remove());
    const el = snapshot();
    stage.append(el);
    s.setAct('honk', 900);
    sound.play('paper');
    s.putDown(el, g.x < innerWidth / 2 ? g.x + s.width() + 10 : g.x - 230, g.y - 60);
    g.pause = 3500;
  }

  // She draws with a crayon in her beak and walks the whole line for it.
  const TIP = { x: 137, y: 114 };
  const POINTS = 40;

  // On steroids the drawing is a pentagram, and something black climbs out of it.
  async function summon([x, y], wait) {
    const devil = add('devil', '<div class="sprite"></div><i></i>');
    devil.style.translate = `${x - 69}px ${y - 100}px`;
    sound.play('gust');
    await wait(900);
    sound.honk(0.55);
    await wait(900);
    s.shout(s.deal('summons'), { ms: 3200 });
    await wait(3400);
    devil.classList.add('fading');
    devil.addEventListener('transitionend', () => devil.remove());
  }

  function scribble() {
    let crayon;
    let line;
    perform(
      async (mine, { wait, walk }) => {
        crayon = s.thing('crayon', '<img src="props/crayon.webp" alt="">');
        line = s.thing('scrawl', '<svg><path/></svg>');
        const path = line.querySelector('path');
        const evil = s.wild();
        const shape = SHAPES[evil ? 'pentagram' : pick(Object.keys(SHAPES).filter((name) => name !== 'pentagram'))];
        const size = Math.min(130, innerHeight * 0.17, innerWidth * 0.17);
        const middle = [between(size + 170, innerWidth - size - 60), between(size + 130, innerHeight - size - 90)];
        const spot = (i) => {
          const [x, y] = shape((i / POINTS) * Math.PI * 2);
          return [middle[0] + x * size - TIP.x, middle[1] + y * size - TIP.y];
        };
        s.take(crayon);
        mine.held = crayon;
        await walk(...spot(0));
        stage.prepend(line);
        Object.assign(mine, { steady: true, pace: 190 });
        g.dir = 1;
        let d = '';
        mine.each = () => {
          const { x, y } = s.beak();
          d += `${d ? 'L' : 'M'}${(x + 9).toFixed(1)} ${(y + 37).toFixed(1)}`;
          path.setAttribute('d', d);
        };
        sound.loop('crayon', 0.6);
        for (let i = 1; i <= POINTS; i++) await walk(...spot(i));
        sound.loop('crayon', 0);
        if (evil) await summon(middle, wait);
        else s.shout(s.deal('drawings'), { ms: 2600 });
      },
      () => {
        sound.loop('crayon', 0);
        crayon.remove();
        fadeLater(line, 20_000);
      },
    );
  }

  function lights() {
    let dark;
    perform(
      async (mine, { wait, walk }) => {
        dark = add('dark', '<div class="eyes"><i></i><i></i></div>');
        const eyes = dark.firstChild;
        mine.pace = 300;
        mine.each = () => (eyes.style.translate = `${g.x + s.width() / 2 + g.dir * 22 - 15}px ${g.y + 30}px`);
        for (let i = 0; i < 3; i++) {
          const { x, y } = s.randomSpot();
          await walk(x, y);
          await wait(500);
        }
        s.scare();
      },
      () => dark.remove(),
    );
  }

  function vanish() {
    perform(
      async (mine, { wait }) => {
        s.gooseEl.classList.add('gone');
        await wait(2600);
        await s.locatePointer();
        g.dir = pointer.x < innerWidth / 2 ? 1 : -1;
        g.x = s.clamp(pointer.x - s.width() / 2 + g.dir * 90, 8, innerWidth - s.width() - 8);
        g.y = s.clamp(pointer.y - 60, 60, innerHeight - s.height() - 60);
        s.gooseEl.classList.remove('gone');
        s.honk();
        s.shout(s.deal('returns'), { ms: 2200 });
        await wait(1200);
      },
      () => s.gooseEl.classList.remove('gone'),
    );
  }

  // He breathes on the screen and writes into the fog with the hand he holds out.
  const PANE = { w: 480, h: 250 };
  const HAND = { x: 97, y: 69 };

  function fog() {
    let pane;
    perform(
      async (mine, { wait, walk }) => {
        const x = between(120, innerWidth - PANE.w - 40);
        const y = between(80, innerHeight - PANE.h - 90);
        pane = s.thing(
          'fog',
          `<svg viewBox="0 0 ${PANE.w} ${PANE.h}"><defs><clipPath id="wiped"><rect height="${PANE.h}" width="0"/></clipPath>` +
            '<radialGradient id="steam"><stop offset=".55" stop-color="#eef3f5" stop-opacity=".9"/><stop offset="1" stop-color="#eef3f5" stop-opacity="0"/></radialGradient>' +
            `<mask id="words"><rect width="100%" height="100%" fill="#fff"/><g clip-path="url(#wiped)"><text x="50%" y="62%" text-anchor="middle"></text></g></mask></defs>` +
            '<rect width="100%" height="100%" fill="url(#steam)" mask="url(#words)"/></svg>',
        );
        Object.assign(pane.style, { left: `${x}px`, top: `${y}px` });
        pane.querySelector('text').textContent = s.deal('fogs');
        await walk(x - HAND.x, y + PANE.h / 2 - HAND.y);
        stage.prepend(pane);
        sound.play('gust');
        await wait(900);
        const wiped = pane.querySelector('clipPath rect');
        mine.pace = 130;
        mine.each = () => wiped.setAttribute('width', Math.max(0, g.x + HAND.x - x));
        sound.play('squeak');
        await walk(x + PANE.w - HAND.x, g.y);
        mine.each = null;
        wiped.setAttribute('width', PANE.w);
      },
      () => pane && fadeLater(pane, 9000),
    );
  }

  function giggle() {
    perform(async (mine, { wait, walk }) => {
      await s.locatePointer();
      const side = pointer.x < innerWidth / 2 ? 1 : -1;
      await walk(s.clamp(pointer.x + side * 110 - s.width() / 2, 8, innerWidth - s.width() - 8), s.clamp(pointer.y - 50, 60, innerHeight - s.height() - 60));
      g.dir = side;
      s.setAct('giggle', 2400);
      sound.play('giggle');
      s.shout(s.deal('giggles'), { ms: 2400, voice: false });
      await wait(2400);
    });
  }

  const VISITOR_SPEED = 260;

  function visit() {
    let v;
    const leave = () => {
      v.balloon.hidden = true;
      v.goal = v.side < 0 ? -200 : innerWidth + 60;
    };
    perform(async (mine, { wait }) => {
      const other = g.who === 'goose' ? 'booh' : 'goose';
      const side = -s.nearSide();
      const { w, h } = s.CHARACTERS[other];
      v = { who: other, side, size: 1, walked: 0, dir: -side, x: side < 0 ? -w - 20 : innerWidth + 20, y: g.y + s.height() - h };
      v.el = add(`goose ${other} visitor`, s.ART[other]);
      Object.assign(v.el.style, { width: `${w}px`, height: `${h}px` });
      v.balloon = add('bubble');
      v.balloon.hidden = true;
      v.goal = side < 0 ? g.x - w - 70 : g.x + s.width() + 70;
      g.dir = side;
      const arrived = new Promise((go) => (v.arrived = go));
      const step = (now, dt) => {
        const way = v.goal - v.x;
        const moving = Math.abs(way) > 2;
        if (moving) {
          const d = Math.sign(way) * Math.min(Math.abs(way), VISITOR_SPEED * dt);
          Object.assign(v, { x: v.x + d, walked: v.walked + Math.abs(d), dir: Math.sign(d) });
        } else v.arrived();
        s.drawVisitor(v, moving, now);
        if (!v.balloon.hidden) s.seat(v.balloon, v);
        if (moving || (v.x > -w && v.x < innerWidth)) return;
        v.el.remove();
        v.balloon.remove();
        s.everyFrame.delete(step);
      };
      s.everyFrame.add(step);
      await arrived;
      const [first, second, last] = s.deal(g.who === 'goose' ? 'visits' : 'visitsBooh');
      const say = (text) => {
        s.fill(v.balloon, text);
        v.balloon.hidden = false;
      };
      say(first);
      await wait(2400);
      v.balloon.hidden = true;
      s.honk();
      s.shout(second, { ms: 2200 });
      await wait(2400);
      say(last);
      await wait(2200);
    }, () => v && leave());
  }

  return { feather, nap, goslings, flock, ceiling, dialog, photo, scribble, lights, vanish, fog, giggle, visit };
}
