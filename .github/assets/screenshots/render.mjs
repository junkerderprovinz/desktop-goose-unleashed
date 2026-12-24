// Takes the README's pictures: starts the browser version with its scripted
// agent, plays each scene over a made-up desktop or dashboard and sets the
// result beside a caption.
//
//     npm run settings
//     npm run ui
//     npm run wasm
//     node .github/assets/screenshots/render.mjs [scene]
//
// Bree Serif and Bree Light are licensed and read from HOUSE_FONTS (default
// %LOCALAPPDATA%\halleluja-fonts). Needs playwright-core with its Chromium,
// installed globally.
import { execSync, spawn } from 'node:child_process';
import { readFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { join } from 'node:path';

const require = createRequire(import.meta.url);
const { chromium } = require(`${execSync('npm root -g').toString().trim()}/playwright-core`);

const here = import.meta.dirname;
const root = join(here, '../../..');
const only = process.argv[2];
const data = (file, type) => `data:${type};base64,${readFileSync(file).toString('base64')}`;
const fonts = process.env.HOUSE_FONTS ?? join(process.env.LOCALAPPDATA, 'halleluja-fonts');
const logo = data(join(here, '../logo-dark.svg'), 'image/svg+xml');

const PORT = 5179;
const GOOSE = `http://localhost:${PORT}/`;
const DASHBOARD = 'http://localhost:7575';
const VIEW = { width: 1120, height: 630 };

const poke = (page, what) => page.evaluate((w) => new BroadcastChannel('goose').postMessage(w), what);
const wait = (page, ms) => page.waitForTimeout(ms);
// The layer that takes the pointer is cut to boxes, and hers is the last.
const whereSheIs = (page) =>
  page.evaluate(() => {
    const boxes = document.getElementById('reach').style.clipPath.split('M').slice(2);
    const [x, y, w, h] = boxes.at(-1).match(/[\d.-]+/g).map(Number);
    return [x + w / 2, y + h / 2];
  });

const SCENES = [
  {
    name: 'server',
    frame: 'nas.local:7575',
    caption: 'Your dashboard has <em>a goose now</em>',
    sub: 'On your server, over any page you like',
    settings: { mode: 'normal' },
    async play(page) {
      await poke(page.frames()[1], 'prank:shout');
      await wait(page, 600);
    },
  },
  {
    name: 'desktop',
    caption: 'Much, much <em>naughtier</em>',
    sub: 'On Windows, macOS and Linux',
    settings: { mode: 'steroids' },
    async play(page) {
      await poke(page, 'prank:army');
      await wait(page, 12800);
    },
  },
  {
    name: 'task',
    caption: 'She asks <em>before she acts</em>',
    sub: 'Click her, type a task, say yes or no',
    settings: { mode: 'normal' },
    async play(page) {
      await page.mouse.click(...(await whereSheIs(page)));
      await page.locator('.panel [name=q]').fill('Tidy up my desktop');
      await page.keyboard.press('Enter');
      await page.locator('.panel .confirm .primary').waitFor();
      await wait(page, 600);
    },
  },
  {
    name: 'booh',
    caption: 'Not a goose person? <em>Boo.</em>',
    sub: 'Sir Booh does the same job and brings his own mischief',
    settings: { helper: 'booh', mode: 'steroids' },
    async play(page) {
      await poke(page, 'prank:castle');
      // By then he has rammed the window twice and stands beside his banner.
      await wait(page, 10500);
    },
  },
  {
    name: 'settings',
    caption: 'Forty kinds of <em>nonsense</em>',
    sub: 'Switch off what you cannot take',
    page: 'settings/index.html',
    window: true,
    settings: { mode: 'steroids', rate: 'normal' },
    async play(page) {
      await page.getByText('Nonsense', { exact: true }).click();
      await wait(page, 500);
    },
  },
];

// A desktop of its own, darker than the one in the browser preview, so the white goose stands out.
const DESKTOP = `
.web #backdrop { background:
  radial-gradient(circle at 78% 20%, #f7edd0 0 26px, transparent 27px),
  radial-gradient(circle at 78% 20%, rgba(247,237,208,.25), transparent 190px),
  linear-gradient(#17233a, #2b4257 55%, #4b6470); }
.web #backdrop::before, .web #backdrop::after { content: ""; position: absolute; left: -10%; right: -10%; bottom: 0; }
.web #backdrop::before { height: 46%; background: #20384a; clip-path: polygon(0 62%, 14% 28%, 24% 52%, 38% 8%, 52% 50%, 63% 26%, 78% 60%, 90% 30%, 100% 55%, 100% 100%, 0 100%); }
.web #backdrop::after { height: 27%; background: #172b39; clip-path: polygon(0 40%, 18% 62%, 34% 24%, 50% 58%, 70% 18%, 86% 50%, 100% 28%, 100% 100%, 0 100%); }
.web #backdrop > * { z-index: 1; }
.web #backdrop .window:not(.settings) { background: #262626; color: #d9d6cf; width: 390px; left: 17%; top: 23%; }
.web #backdrop .window:not(.settings) .bar { background: #333; }
.web #backdrop .window:not(.settings) .bar i { background: #6b6b6b; }
.web #backdrop .taskbar { background: rgba(12, 16, 22, .7); }
`;

const TILES = [
  ['Photos', '18,204 pictures'], ['Backups', 'Last night, all fine'], ['Downloads', '3 waiting'],
  ['Music', '412 albums'], ['Recipes', 'Goulash again'], ['Weather', '4 °C, drizzle'],
  ['Media', 'Nothing playing'], ['Notes', '27 open'], ['Doorbell', 'Quiet'],
];
const dashboard = `<!doctype html><meta charset="utf-8"><title>Home</title><style>
:root { color-scheme: dark; }
body { margin: 0; min-height: 100vh; padding: 34px 40px; box-sizing: border-box; background: #14171c; color: #eceae5; font: 15px/1.4 system-ui, sans-serif; }
h1 { margin: 0 0 22px; font-size: 24px; }
div { display: grid; grid-template-columns: repeat(3, 1fr); gap: 16px; }
section { padding: 22px 20px 26px; border-radius: 14px; background: #20252d; }
section::before { content: ""; display: block; width: 34px; height: 34px; margin-bottom: 14px; border-radius: 9px; background: var(--c); }
b { display: block; font-size: 16px; } span { color: #9aa1ab; }
</style><h1>Home</h1><div>${TILES.map(([name, line], i) => `<section style="--c:hsl(${i * 40 + 200} 45% 52%)"><b>${name}</b><span>${line}</span></section>`).join('')}</div>
<script src="${GOOSE}overlay.js"></script>`;

const STYLE = `
@font-face { font-family: "Bree Serif"; src: url(${data(join(fonts, 'bree-serif-regular.ttf'), 'font/ttf')}); }
@font-face { font-family: Bree; src: url(${data(join(fonts, 'bree-light.ttf'), 'font/ttf')}); }
* { box-sizing: border-box; margin: 0; }
body { position: relative; width: 1920px; height: 1000px; overflow: hidden; background: radial-gradient(55% 60% at 62% 35%, #26231d, #0f0e0c 72%); font-family: Bree, sans-serif; }
.mark { position: absolute; width: 50%; left: -9%; top: -2%; transform: rotate(-10deg); opacity: .32;
  filter: grayscale(1) brightness(.36) contrast(1.2) drop-shadow(-2px -2px 0 rgba(255,255,255,.16)) drop-shadow(12px 18px 26px rgba(0,0,0,.85)); }
.vignette { position: absolute; inset: 0; box-shadow: inset 0 0 200px rgba(0,0,0,.6); }
.copy { position: absolute; left: 84px; top: 0; bottom: 0; width: 470px; display: flex; flex-direction: column; justify-content: center; gap: 28px; }
.copy img { width: 128px; margin-left: -14px; }
h1 { font: 400 64px/1.12 "Bree Serif", serif; color: #f4f4f4; text-wrap: balance; }
h1 em { font-style: normal; color: #fcc419; }
.sub { font-size: 28px; line-height: 1.35; color: #9d9481; }
.stage { position: absolute; left: 600px; width: 1270px; top: 50%; translate: 0 -50%; perspective: 2400px; }
.floor { position: absolute; left: 12%; right: 12%; bottom: -4%; height: 8%; border-radius: 50%; background: rgba(0,0,0,.8); filter: blur(30px); }
.win { position: relative; transform: rotateY(-8deg) rotateX(2deg); border-radius: 14px; overflow: hidden; background: #161616;
  box-shadow: 0 0 0 1px #3c3c3c, 0 2px 4px rgba(0,0,0,.35), 0 18px 36px rgba(0,0,0,.45), 0 52px 100px rgba(0,0,0,.55); }
.win > img { display: block; width: 100%; }
.screen { border: 12px solid #101010; }
.bar { display: flex; align-items: center; gap: 12px; height: 46px; padding: 0 16px; background: #2a2a2a; color: #d6d6d6; font: 16px system-ui, sans-serif; }
.bar img { width: 24px; }
.url { flex: 1; padding: 6px 18px; border-radius: 16px; background: #1a1a1a; color: #c9c9c9; font-size: 15px; }
.nav { width: 10px; height: 10px; border: solid #9a9a9a; border-width: 0 0 2px 2px; rotate: 45deg; }
.nav + .nav { rotate: 225deg; border-color: #5a5a5a; }
.glare { position: absolute; inset: 0; background: linear-gradient(118deg, rgba(255,255,255,.07), rgba(255,255,255,.02) 28%, transparent 42%); }
`;

function sheet(shot, { frame, window, caption, sub }) {
  let bar = '';
  if (frame) bar = `<div class="bar"><i class="nav"></i><i class="nav"></i><span class="url">${frame}</span></div>`;
  if (window) bar = `<div class="bar"><img src="${logo}">Desktop Goose Unleashed</div>`;
  return `<!doctype html><meta charset="utf-8"><style>${STYLE}</style>
<img class="mark" src="${logo}"><div class="vignette"></div>
<div class="copy"><img src="${logo}"><h1>${caption}</h1><p class="sub">${sub}</p></div>
<div class="stage"><div class="floor"></div><div class="win${bar ? '' : ' screen'}">${bar}<img src="${shot}"><div class="glare"></div></div></div>`;
}

async function capture(browser, scene) {
  const context = await browser.newContext({ viewport: VIEW, deviceScaleFactor: 2, colorScheme: 'dark', locale: 'en-US' });
  const settings = { helper: 'goose', sound: false, language: 'en', theme: 'dark', specialDays: false, rate: 'rare', ...scene.settings };
  await context.addInitScript((s) => {
    localStorage.setItem('goose-settings', JSON.stringify(s));
    // The same dice every time, so a scene can be taken again.
    let seed = 7;
    Math.random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  }, settings);
  const page = await context.newPage();
  await page.goto(scene.frame ? `${DASHBOARD}/` : GOOSE + (scene.page ?? ''));
  if (!scene.frame && !scene.page) await page.addStyleTag({ content: DESKTOP });
  await wait(page, 1500);
  await scene.play(page);
  const shot = await page.screenshot();
  await context.close();
  return `data:image/png;base64,${shot.toString('base64')}`;
}

execSync('cargo build --locked --package goose-server', { cwd: root, stdio: 'inherit' });
const server = spawn(join(root, 'target/debug/goose-server'), { cwd: root, env: { ...process.env, PORT, GOOSE_SITES: DASHBOARD }, stdio: ['ignore', 'pipe', 'inherit'] });
await new Promise((ready) => server.stdout.once('data', ready));
const home = createServer((_, res) => res.end(dashboard)).listen(7575);
const browser = await chromium.launch();
try {
  for (const scene of SCENES.filter(({ name }) => !only || name === only)) {
    const page = await browser.newPage({ viewport: { width: 1920, height: 1000 } });
    await page.setContent(sheet(await capture(browser, scene), scene));
    await page.evaluate(() => document.fonts.ready);
    await page.screenshot({ path: join(here, `${scene.name}.png`) });
    await page.close();
    console.log(`${scene.name}.png`);
  }
} finally {
  await browser.close();
  home.close();
  server.kill();
}
