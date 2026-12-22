// The pranks that only come out on steroids. `s` is what app.js shares, see nonsense.js.
import * as sound from './sound.js';
import { letters, t } from './i18n.js';
import { direction } from './store.js';

const between = (lo, hi) => lo + Math.random() * Math.max(0, hi - lo);
const pick = (list) => list[Math.floor(Math.random() * list.length)];

const RECRUITS = 6;
const BANNER = '<svg viewBox="0 0 46 72"><rect x="3" y="2" width="3" height="70" rx="1.5" fill="#7a5230"/><circle cx="4.5" cy="3" r="3" fill="#d9b44a"/><path class="cloth" d="M6 6 H44 L34 17 L44 28 H6 Z" fill="#c8322b" stroke="#8e1f1a" stroke-width="1.2"/></svg>';
// The tip of her open beak in the stretched-out honk, with the fury's 1.12 scale on it.
const BEAK_OUT = { x: 140, y: 28 };
const BELLOW_MS = 2000;
// How long her head takes to come forward.
const SNAP_OUT_MS = 170;
const STRIDE = 55;
// Marching speed in pixels per second, about one stride per beat.
const MARCH = 98;

export function wild(s) {
  const { g, stage, pointer, perform, add, fadeLater } = s;
  const floor = () => innerHeight - 60;
  // The pretend desktop of the browser preview, absent on a real one.
  const backdrop = () => document.getElementById('backdrop')?.checkVisibility() && document.getElementById('backdrop');

  // Safety glass breaks like a spider web: straight cracks run out from the hit, rings join them, and the middle is crushed white.
  function shatter(x, y) {
    const far = Math.max(innerWidth, innerHeight) * 0.6;
    const arms = [];
    const count = 11 + Math.floor(Math.random() * 6);
    for (let i = 0; i < count; i++) {
      let angle = (i / count) * Math.PI * 2 + between(-0.18, 0.18);
      const length = far * between(0.45, 1);
      const points = [[x, y, 0]];
      for (let run = 0; run < length; ) {
        const step = between(18, 70);
        run += step;
        angle += Math.random() < 0.25 ? between(-0.22, 0.22) : between(-0.05, 0.05);
        const [px, py] = points.at(-1);
        points.push([px + Math.cos(angle) * step, py + Math.sin(angle) * step, run]);
      }
      arms.push(points);
    }
    const along = (arm, r) => {
      for (let i = 1; i < arm.length; i++) {
        if (arm[i][2] >= r) {
          const k = (r - arm[i - 1][2]) / (arm[i][2] - arm[i - 1][2]);
          return [arm[i - 1][0] + (arm[i][0] - arm[i - 1][0]) * k, arm[i - 1][1] + (arm[i][1] - arm[i - 1][1]) * k, r];
        }
      }
      return null;
    };
    const rings = [];
    for (let r = between(14, 22); r < far * 0.5; r *= between(1.5, 1.9)) {
      for (let i = 0; i < count; i++) {
        if (Math.random() < 0.3 + r / far) continue;
        const a = along(arms[i], r * between(0.9, 1.1));
        const b = along(arms[(i + 1) % count], r * between(0.9, 1.1));
        if (a && b) rings.push([a, b, r]);
      }
    }
    // A long crack sometimes splits off a shorter one at a shallow angle.
    for (const arm of arms.slice()) {
      if (arm.length < 4 || Math.random() < 0.45) continue;
      const from = arm[Math.floor(between(2, arm.length - 1))];
      const turn = Math.atan2(arm.at(-1)[1] - y, arm.at(-1)[0] - x) + pick([-1, 1]) * between(0.25, 0.6);
      const length = between(60, 220);
      arms.push([from, [from[0] + Math.cos(turn) * length, from[1] + Math.sin(turn) * length, from[2] + length]]);
    }
    const fmt = ([a, b]) => `${a.toFixed(1)} ${b.toFixed(1)}`;
    // The stretch of the web between two distances from the hit, so every peck carries it further.
    return (from, to) => {
      let d = '';
      for (const arm of arms) {
        const piece = [];
        for (let i = 1; i < arm.length; i++) {
          const [p, q] = [arm[i - 1], arm[i]];
          if (q[2] <= from || p[2] >= to) continue;
          if (!piece.length) piece.push(p[2] < from ? along(arm, from) : p);
          piece.push(q[2] > to ? along(arm, to) : q);
        }
        if (piece.length > 1) d += `M${piece.map(fmt).join('L')}`;
      }
      for (const [a, b, r] of rings) {
        if (r <= from || r > to) continue;
        // Rings bow outwards a little, the way the glass gives around the hit.
        const [mx, my] = [(a[0] + b[0]) / 2 - x, (a[1] + b[1]) / 2 - y];
        const bow = 1 + between(0.04, 0.14);
        d += `M${fmt(a)}Q${fmt([x + mx * bow, y + my * bow])} ${fmt(b)}`;
      }
      // Right around the hit the glass is crazed into many tiny splinters.
      if (from === 0) {
        for (let i = 0; i < 26; i++) {
          const a = between(0, Math.PI * 2);
          const r = between(3, Math.min(to, 34));
          const [sx, sy] = [x + Math.cos(a) * r, y + Math.sin(a) * r];
          const turn = a + between(-1.4, 1.4);
          const length = between(4, 12);
          d += `M${fmt([sx, sy])}L${fmt([sx + Math.cos(turn) * length, sy + Math.sin(turn) * length])}`;
        }
      }
      return d;
    };
  }

  // She turns to the glass and pecks at it, and every peck cracks it further until it gives.
  function crack() {
    const panes = [];
    perform(async (mine, { wait, walk }) => {
      await walk(between(innerWidth * 0.25, innerWidth * 0.7), between(160, floor() - 220));
      g.dir = 1;
      s.gooseEl.classList.add('front');
      await wait(600);
      let web;
      let was = 0;
      for (const reach of [0, 40, 140, Infinity]) {
        s.lunge();
        sound.play('tap', 1.2);
        await wait(80);
        if (reach) {
          if (!web) {
            const art = s.gooseEl.querySelector('.sprite').getBoundingClientRect();
            // The tip of her beak in the knock picture, where it meets the glass.
            const [x, y] = [art.left + art.width / 2, art.bottom - art.height * 0.39];
            web = shatter(x, y);
            const crush = Array.from({ length: 12 }, (_, i) => {
              const a = (i / 12) * Math.PI * 2;
              const r = between(6, 13);
              return `${(x + Math.cos(a) * r).toFixed(1)} ${(y + Math.sin(a) * r).toFixed(1)}`;
            });
            panes.push(add('crack', `<svg><path class="crush" d="M${crush.join('L')}Z"/></svg>`));
          }
          const d = web(was, reach);
          was = reach;
          panes.push(add('crack', `<svg><path class="glint" d="${d}"/><path class="shade" d="${d}"/><path d="${d}"/></svg>`));
          sound.play('crack', reach === Infinity ? 1 : 0.45);
        }
        await wait(reach === 140 ? 900 : 620);
      }
      s.startle();
      s.gooseEl.classList.remove('front');
      await wait(700);
      s.shout(s.deal('cracks'), { ms: 2400 });
      await wait(2400);
    }, () => {
      s.gooseEl.classList.remove('front');
      setTimeout(() => {
        for (const pane of panes) {
          pane.classList.add('healing');
          pane.addEventListener('transitionend', () => pane.remove());
        }
      }, 5000);
    });
  }

  // A goose army marches across in spiked helmets, knives out, with her in front and the band playing.
  function army() {
    const troop = [];
    perform(
      async (mine, { wait, walk }) => {
        const dir = Math.random() < 0.5 ? 1 : -1;
        const y = Math.min(floor() - s.height() - 10, Math.max(120, g.y));
        await walk(dir > 0 ? -s.width() - 20 : innerWidth + 20, y);
        g.dir = dir;
        const { w, h } = s.CHARACTERS.goose;
        for (let i = 0; i < RECRUITS; i++) {
          const el = add('goose recruit', s.ART.goose);
          Object.assign(el.style, { width: `${w}px`, height: `${h}px` });
          troop.push({ el, rank: i + 1, lane: i % 2 ? 26 : -8 });
        }
        mine.knife = true;
        mine.pace = MARCH;
        let start = null;
        g.helmet = true;
        sound.strikeUp('march');
        // They march in step with her, so every recruit shows the frame she shows.
        mine.each = () => {
          const played = sound.beat();
          if (played != null) {
            start ??= Math.round(g.walked / STRIDE - played) * STRIDE;
            mine.pace = Math.max(20, MARCH + (start + played * STRIDE - g.walked) * 5);
          }
          for (const r of troop) {
            const x = g.x - dir * r.rank * 92;
            const bob = g.col % 4 === 1 || g.col % 4 === 2 ? -2 : 0;
            r.el.style.transform = `translate(${x}px, ${g.y + r.lane + bob}px)`;
            const figure = r.el.firstElementChild;
            figure.style.scale = `${dir} 1`;
            figure.style.backgroundPosition = `${-g.col * w}px ${-3 * h}px`;
            s.helmet(figure, g.col, 3);
          }
        };
        s.shout(s.deal('marches'), { ms: 2600 });
        const far = dir > 0 ? innerWidth + RECRUITS * 92 + 40 : -s.width() - RECRUITS * 92 - 40;
        await walk(far, y);
        sound.silence();
        g.helmet = false;
        await wait(300);
        g.x = dir > 0 ? innerWidth + 10 : -s.width() - 10;
        const back = s.wayBackIn(-dir);
        await walk(back.x, back.y);
      },
      () => {
        sound.silence();
        g.helmet = false;
        troop.forEach((r) => r.el.remove());
      },
    );
  }

  // She leans on the edge of the screen until everything on it tilts. A click puts it straight again.
  function tilt() {
    const target = backdrop() || stage;
    let screen;
    perform(async (mine, { wait, walk }) => {
      const side = s.nearSide();
      await walk(side < 0 ? 4 : innerWidth - s.width() - 4, floor() - s.height());
      g.dir = side;
      mine.shoving = true;
      s.setAct('walk');
      const picture = await s.screenshot();
      await wait(0);
      if (picture) {
        screen = picture;
        stage.prepend(screen);
      }
      target.style.transformOrigin = side < 0 ? '0% 100%' : '100% 100%';
      target.classList.add('tilting');
      await wait(30);
      target.style.rotate = `${-side * between(3, 6)}deg`;
      sound.play('scrape', 0.7);
      await wait(1400);
      mine.shoving = false;
      s.setAct('idle');
      s.shout(s.deal('tilts'), { ms: 2400 });
      await new Promise((go) => {
        const done = () => {
          document.removeEventListener('pointerdown', done, true);
          clearTimeout(timer);
          go();
        };
        const timer = setTimeout(done, 12000);
        document.addEventListener('pointerdown', done, true);
      });
      await wait(0);
      target.style.rotate = '';
      s.shout(s.deal('straightened'), { ms: 2200 });
      await wait(900);
    }, () => {
      target.style.rotate = '';
      target.classList.remove('tilting');
      screen?.remove();
    });
  }

  // Spray paint, one big letter after the other, from a can she holds in her beak.
  function graffiti() {
    let wall;
    perform(
      async (mine, { wait, walk }) => {
        const words = t('tag');
        const size = Math.min(170, (innerWidth * 0.8) / (words.length * 0.55));
        const y0 = between(innerHeight * 0.3, innerHeight * 0.55);
        // The letters only show where paint has landed: every puff of the can adds a soft dot to the mask.
        const id = `paint${Date.now()}`;
        wall = add('graffiti', `<svg><defs><filter id="${id}-soft"><feGaussianBlur stdDeviation="${(size * 0.035).toFixed(1)}"/></filter><mask id="${id}" maskUnits="userSpaceOnUse"><g filter="url(#${id}-soft)"></g></mask></defs><text y="${y0}" style="font-size:${size}px" mask="url(#${id})">${words}</text><g class="mist"></g></svg>`);
        const text = wall.querySelector('text');
        const paint = wall.querySelector('mask g');
        const mist = wall.querySelector('.mist');
        await document.fonts.load(`${size}px "Sedgwick Ave Display"`);
        const x0 = (innerWidth - text.getComputedTextLength()) / 2;
        text.setAttribute('x', x0);
        const can = s.thing('can', '<svg viewBox="0 0 24 44"><rect x="3" y="8" width="18" height="34" rx="4" fill="#d6332f"/><rect x="3" y="8" width="18" height="7" fill="#f1f1f1"/><rect x="8" y="1" width="8" height="8" rx="2" fill="#2b2b2b"/></svg>');
        s.take(can);
        mine.held = can;
        const dot = (group, x, y, r, extra = '') => group.insertAdjacentHTML('beforeend', `<circle cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="${r.toFixed(1)}" ${extra}/>`);
        const nozzle = size * 0.11;
        const first = text.getExtentOfChar(0);
        await walk(first.x - size * 0.3 - s.width() * 0.75, y0 - size * 0.5);
        for (let i = 0; i < words.length; i++) {
          if (words[i] === ' ') continue;
          const box = text.getExtentOfChar(i);
          const lanes = Math.max(2, Math.ceil(box.width / (nozzle * 1.3)));
          const ms = 260 + lanes * 150;
          // She walks along while she sprays, so the can stays at the letter.
          const going = walk(box.x + box.width - size * 0.3 - s.width() * 0.75, y0 - size * 0.5);
          sound.loop('spray', 0.6, 0.03);
          const start = performance.now();
          for (let k = 0, last = 0; k < 1; await wait(16)) {
            k = Math.min(1, (performance.now() - start) / ms);
            // Up and down strokes from left to right, the way a can covers a letter.
            for (let u = last; u <= k; u += 0.012) {
              const lane = Math.min(lanes - 1, Math.floor(u * lanes));
              const along = (u * lanes) % 1;
              const up = lane % 2 ? 1 - along : along;
              const x = box.x + ((lane + 0.5) / lanes) * box.width + between(-2, 2);
              const y = box.y + up * box.height + between(-2, 2);
              dot(paint, x, y, nozzle * between(0.8, 1.2), 'fill="#fff"');
              if (Math.random() < 0.8) dot(mist, x + between(-1.6, 1.6) * nozzle, y + between(-1.6, 1.6) * nozzle, between(0.6, 1.8), `fill="#e8312a" opacity="${between(0.25, 0.6).toFixed(2)}"`);
            }
            last = k;
          }
          sound.loop('spray', 0, 0.05);
          // Too much paint in one spot runs down the wall.
          if (Math.random() < 0.35) {
            const x = box.x + between(0.2, 0.8) * box.width;
            mist.insertAdjacentHTML('beforeend', `<line class="drip" x1="${x.toFixed(1)}" y1="${(box.y + box.height * 0.7).toFixed(1)}" x2="${x.toFixed(1)}" y2="${(box.y + box.height * 0.7 + between(18, 50)).toFixed(1)}"/>`);
          }
          await going;
          await wait(120);
        }
        mine.held = null;
        s.putDown(can);
        fadeLater(can, 20000);
        s.honk();
        s.shout(s.deal('tags'), { ms: 2400 });
        await wait(2400);
      },
      () => {
        sound.loop('spray', 0, 0.05);
        if (wall) {
          setTimeout(() => wall.classList.add('fading'), 9000);
          wall.addEventListener('transitionend', () => wall.remove());
        }
      },
    );
  }

  // Red in the face, one long breath in, then a honk that shakes the screen. Afterwards a few feathers and a straight face.
  // The beam leaves the tip of her beak, as it sits in the stretched-out honk, and runs to the edge of the screen.
  function laser() {
    const x = s.across(BEAK_OUT.x);
    const y = g.y + BEAK_OUT.y;
    const el = add('laser', '<i></i>');
    const length = g.dir > 0 ? innerWidth - x + 40 : x + 40;
    Object.assign(el.style, { left: `${g.dir > 0 ? x : x - length}px`, top: `${y - 32}px`, width: `${length}px` });
    el.classList.toggle('leftward', g.dir < 0);
    return { el, x, y };
  }

  function tantrum() {
    let beam;
    perform(
      async (mine, { wait }) => {
        s.gooseEl.classList.add('furious');
        s.setAct('idle');
        sound.play('hiss', 0.6);
        await wait(800);
        s.gooseEl.classList.add('inhaling');
        s.setAct('inhale');
        sound.play('inhale');
        await wait(1200);
        s.gooseEl.classList.remove('inhaling');
        s.gooseEl.classList.add('bellowing');
        s.setAct('bellow');
        sound.bellow(BELLOW_MS / 1000);
        await wait(SNAP_OUT_MS);
        beam = laser();
        const ring = add('blast', '');
        Object.assign(ring.style, { left: `${beam.x - 20}px`, top: `${beam.y - 20}px` });
        ring.addEventListener('animationend', () => ring.remove());
        const shaken = backdrop() || stage;
        shaken.classList.add('quaking');
        s.shout(t('bellow'), { ms: BELLOW_MS, voice: false });
        await wait(BELLOW_MS - SNAP_OUT_MS);
        beam.el.classList.add('spent');
        await wait(300);
        beam.el.remove();
        shaken.classList.remove('quaking');
        s.gooseEl.classList.remove('furious', 'bellowing');
        s.setAct('unwind');
        await wait(550);
        s.setAct('idle');
        s.gooseEl.classList.add('shivering');
        for (let i = 0; i < 4; i++) {
          const f = s.litter('feather', '<img src="props/feather.webp" alt="">');
          f.style.left = `${g.x - 20 + i * 45 + between(-8, 8)}px`;
          f.style.top = `${g.y + between(105, 130)}px`;
          s.gooseEl.before(f);
          fadeLater(f, 15000 + i * 2000);
        }
        await wait(900);
        s.gooseEl.classList.remove('shivering');
        s.shout(s.deal('tantrums'), { ms: 2400 });
        await wait(2400);
      },
      () => {
        s.gooseEl.classList.remove('furious', 'inhaling', 'bellowing', 'shivering');
        (backdrop() || stage).classList.remove('quaking');
        beam?.el.remove();
      },
    );
  }

  // Things float up, circle once and come down somewhere else.
  function poltergeist() {
    perform(async (mine, { wait }) => {
      const desk = backdrop();
      const things = [...(desk ? desk.querySelectorAll('.icon, .window') : []), ...stage.querySelectorAll('.thing:not(.pointer)')].slice(0, 8);
      s.setAct('giggle', 1600);
      sound.play('moan', 0.6);
      if (!things.length) {
        s.shout(s.deal('poltergeists'), { ms: 2400, voice: false });
        return wait(2400);
      }
      const flights = things.map((el, i) => {
        const turn = between(-30, 30);
        const [dx, dy] = [between(-260, 260), between(-160, 120)];
        return el.animate(
          [
            { translate: '0 0', rotate: '0deg' },
            { translate: `${dx * 0.3}px -90px`, rotate: `${turn}deg`, offset: 0.3 },
            { translate: `${dx * 0.7 + 60}px ${dy - 140}px`, rotate: `${-turn}deg`, offset: 0.6 },
            { translate: `${dx}px ${dy}px`, rotate: `${turn / 3}deg` },
          ],
          { duration: 3200, delay: i * 160, easing: 'ease-in-out', fill: 'forwards' },
        );
      });
      await wait(3400 + things.length * 160);
      s.shout(s.deal('poltergeists'), { ms: 2400, voice: false });
      sound.play('giggle');
      await wait(2600);
      // The desk of the preview has to stay usable, so it drifts back after a while.
      setTimeout(() => flights.forEach((f) => f.reverse()), 20000);
    });
  }

  function behind() {
    let words;
    perform(
      async (mine, { wait }) => {
        words = add('shaky', `<span dir="${direction()}">${t('behindYou').split(' ').map((word) => letters(word).map((c, i) => `<i style="animation-delay:${-i * 87}ms">${c}</i>`).join('')).join(' ')}</span>`);
        sound.play('moan', 0.5);
        await wait(2600);
        const side = g.x < innerWidth / 2 ? 1 : -1;
        g.dir = side;
        s.setAct('giggle', 2400);
        sound.play('giggle');
        s.shout(s.deal('giggles'), { ms: 2400, voice: false });
        await wait(2400);
      },
      () => {
        words?.classList.add('fading');
        words?.addEventListener('transitionend', () => words.remove());
      },
    );
  }

  // A text window that types "Booh booh booh" by itself. On a real desktop he brings his own window.
  function editor() {
    let own;
    perform(
      async (mine, { wait, walk }) => {
        let page = backdrop()?.querySelector('.window p');
        if (!page) {
          own = add('window haunted', '<div class="bar"><i></i><i></i><i></i>untitled.txt</div><p></p>');
          Object.assign(own.style, { left: `${between(80, innerWidth - 480)}px`, top: `${between(80, innerHeight - 380)}px` });
          page = own.querySelector('p');
        }
        const before = page.textContent;
        const box = page.getBoundingClientRect();
        await walk(box.right + 20, box.top - 20);
        g.dir = -1;
        const line = `${t('booLine')}\n`;
        page.classList.add('possessed');
        page.textContent = '';
        sound.loop('typing', 0.6, 0.02);
        for (let row = 0; row < 4; row++) {
          for (const c of line) {
            page.textContent += c;
            await wait(c === ' ' ? 60 : between(60, 140));
          }
        }
        sound.loop('typing', 0, 0.05);
        s.setAct('giggle', 1600);
        sound.play('giggle');
        await wait(2600);
        page.textContent = before;
        page.classList.remove('possessed');
        s.shout(s.deal('editors'), { ms: 2400, voice: false });
        await wait(2400);
      },
      () => {
        sound.loop('typing', 0, 0.05);
        own?.remove();
      },
    );
  }

  // In armour he storms the window in front, rams it twice with his lance and plants his banner on top.
  function castle() {
    let banner;
    perform(
      async (mine, { wait, walk }) => {
        g.armoured = true;
        sound.play('whoosh');
        s.shout(s.deal('sieges'), { ms: 2200 });
        await wait(1800);
        const found = await s.windowInFront();
        // Without a window to take he settles for the taskbar.
        const keep = found && found.w > 160 && found.y > 60 ? found : { x: innerWidth / 2 - 120, y: innerHeight - 48, w: 240 };
        const dir = keep.x + keep.w / 2 > g.x + s.width() / 2 ? 1 : -1;
        const gate = dir > 0 ? keep.x - s.width() + 12 : keep.x + keep.w - 12;
        const y = Math.min(keep.y + 8, floor() - s.height());
        const back = (d) => Math.min(Math.max(gate - dir * d, 8), innerWidth - s.width() - 8);
        await walk(back(280), y);
        mine.pace = 560;
        for (let i = 0; i < 2; i++) {
          await walk(gate, y);
          sound.play('knife');
          s.shout(s.deal('rams'), { ms: 900 });
          stage.classList.add('knocked');
          setTimeout(() => stage.classList.remove('knocked'), 600);
          // He backs off with his lance still on the gate.
          mine.steady = true;
          await walk(back(140), y);
          mine.steady = false;
        }
        mine.pace = 0;
        const top = { x: keep.x + keep.w / 2, y: keep.y };
        await walk(top.x - s.width() / 2 - 30, top.y - s.height() + 4);
        banner = add('banner', BANNER);
        Object.assign(banner.style, { left: `${top.x}px`, top: `${top.y - 70}px` });
        sound.play('whoosh', 0.5);
        await wait(500);
        s.shout(s.deal('conquests'), { ms: 2800 });
        await wait(2800);
      },
      () => {
        g.armoured = false;
        if (banner) fadeLater(banner, 15000);
      },
    );
  }

  return { castle, crack, army, tilt, graffiti, tantrum, poltergeist, behind, editor, hostage: () => s.stealPointer(true) };
}
