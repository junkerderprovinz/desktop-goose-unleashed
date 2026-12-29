// Takes the README's pictures: starts the browser version with its scripted
// agent, plays each scene over a made-up desktop or dashboard and lets
// scripts/frame_screenshots.py set the result into a dark and a light frame.
//
//     npm run settings
//     npm run ui
//     npm run wasm
//     node .github/assets/screenshots/render.mjs [scene]
//
// Needs uv, and playwright-core with its Chromium, installed globally.
import { execFileSync, execSync, spawn } from 'node:child_process';
import { mkdtempSync, rmSync } from 'node:fs';
import { createServer } from 'node:http';
import { createRequire } from 'node:module';
import { tmpdir } from 'node:os';
import { join } from 'node:path';

const require = createRequire(import.meta.url);
const { chromium } = require(`${execSync('npm root -g').toString().trim()}/playwright-core`);

const here = import.meta.dirname;
const root = join(here, '../../..');
const only = process.argv[2];
const shots = mkdtempSync(join(tmpdir(), 'goose-shots-'));

const PORT = 5179;
const GOOSE = `http://localhost:${PORT}/`;
const DASHBOARD = 'http://localhost:7575';
// Close enough to see her well. The settings and the heist need the room of a real window.
const VIEW = { width: 960, height: 640 };
const WINDOW = { width: 1080, height: 720 };

const poke = (page, what) => page.evaluate((w) => new BroadcastChannel('goose').postMessage(w), what);
const wait = (page, ms) => page.waitForTimeout(ms);
// The layer that takes the pointer is cut to boxes, and hers is the last.
const whereSheIs = async (page) => {
  const box = await page.waitForFunction(() => document.getElementById('reach').style.clipPath.split('M').slice(2).at(-1));
  const [x, y, w, h] = (await box.jsonValue()).match(/[\d.-]+/g).map(Number);
  return [x + w / 2, y + h / 2];
};

const SCENES = [
  {
    name: 'server',
    dashboard: true,
    settings: { mode: 'normal' },
    async play(page) {
      await poke(page.frames()[1], 'prank:shout');
      await wait(page, 600);
    },
  },
  {
    name: 'desktop',
    settings: { mode: 'steroids' },
    async play(page) {
      await poke(page, 'prank:army');
      await wait(page, 12800);
    },
  },
  {
    name: 'task',
    settings: { mode: 'normal' },
    async play(page) {
      await page.addStyleTag({ content: '.web #backdrop .window { display: none; }' });
      await page.mouse.click(...(await whereSheIs(page)));
      await page.locator('.panel [name=q]').fill('Tidy up my desktop');
      await page.keyboard.press('Enter');
      await page.locator('.panel .confirm .primary').waitFor();
      await wait(page, 600);
    },
  },
  {
    name: 'booh',
    settings: { helper: 'booh', mode: 'steroids' },
    async play(page) {
      await poke(page, 'prank:castle');
      // By then he has rammed the window twice and stands beside his banner.
      await wait(page, 10500);
    },
  },
  {
    name: 'loot',
    view: WINDOW,
    settings: { helper: 'raccoon', mode: 'steroids' },
    async play(page) {
      await whereSheIs(page);
      await poke(page, 'prank:heist');
      // The goose with the torch has come in, and the painting is still there.
      await wait(page, 10650);
    },
  },
  {
    name: 'settings',
    page: 'settings/index.html',
    view: WINDOW,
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
.web #backdrop .window:not(.settings) { background: #262626; color: #d9d6cf; width: 430px; left: 30%; top: 27%; }
.web #backdrop .window:not(.settings) .bar { background: #333; }
.web #backdrop .window:not(.settings) .bar i { background: #6b6b6b; }
.web #backdrop .taskbar { display: none; }
`;

const TILES = [
  ['Photos', '18,204 pictures'], ['Backups', 'Last night, all fine'], ['Downloads', '3 waiting'],
  ['Music', '412 albums'], ['Recipes', 'Goulash again'], ['Weather', '4 °C, drizzle'],
  ['Media', 'Nothing playing'], ['Notes', '27 open'], ['Doorbell', 'Quiet'],
];
const dashboard = `<!doctype html><meta charset="utf-8"><title>Home</title><style>
:root { color-scheme: dark; }
body { display: flex; flex-direction: column; margin: 0; height: 100vh; padding: 30px 36px; box-sizing: border-box; background: #14171c; color: #eceae5; font: 15px/1.4 system-ui, sans-serif; }
h1 { margin: 0 0 22px; font-size: 24px; }
div { display: grid; flex: 1; grid-template: repeat(3, 1fr) / repeat(3, 1fr); gap: 16px; }
section { padding: 22px 20px 26px; border-radius: 14px; background: #20252d; }
section::before { content: ""; display: block; width: 34px; height: 34px; margin-bottom: 14px; border-radius: 9px; background: var(--c); }
b { display: block; font-size: 16px; } span { color: #9aa1ab; }
</style><h1>Home</h1><div>${TILES.map(([name, line], i) => `<section style="--c:hsl(${i * 40 + 200} 45% 52%)"><b>${name}</b><span>${line}</span></section>`).join('')}</div>
<script src="${GOOSE}overlay.js"></script>`;

async function capture(browser, scene) {
  const context = await browser.newContext({ viewport: scene.view ?? VIEW, deviceScaleFactor: 3, colorScheme: 'dark', locale: 'en-US' });
  const settings = { helper: 'goose', sound: false, language: 'en', theme: 'dark', specialDays: false, rate: 'rare', ...scene.settings };
  await context.addInitScript((s) => {
    localStorage.setItem('goose-settings', JSON.stringify(s));
    // The same dice every time, so a scene can be taken again.
    let seed = 7;
    Math.random = () => (seed = (seed * 16807) % 2147483647) / 2147483647;
  }, settings);
  const page = await context.newPage();
  await page.goto(scene.dashboard ? `${DASHBOARD}/` : GOOSE + (scene.page ?? ''));
  if (!scene.dashboard && !scene.page) await page.addStyleTag({ content: DESKTOP });
  await wait(page, 1500);
  await scene.play(page);
  const shot = join(shots, `${scene.name}.png`);
  await page.screenshot({ path: shot });
  await context.close();
  return shot;
}

const FRAME = ['run', '--no-project', '--python', '3.13', '--with', 'bpy', '--with', 'pillow',
  '--extra-index-url', 'https://download.blender.org/pypi/', 'python', join(root, 'scripts/frame_screenshots.py')];
const frame = (shot, name, ...options) =>
  execFileSync('uv', [...FRAME, ...options, 'window', shot, join(here, `${name}.png`)], { stdio: ['ignore', 'ignore', 'inherit'] });

execSync('cargo build --locked --package goose-server', { cwd: root, stdio: 'inherit' });
const server = spawn(join(root, 'target/debug/goose-server'), { cwd: root, env: { ...process.env, PORT, GOOSE_SITES: DASHBOARD }, stdio: ['ignore', 'pipe', 'inherit'] });
await new Promise((ready) => server.stdout.once('data', ready));
const home = createServer((_, res) => res.end(dashboard)).listen(7575);
const browser = await chromium.launch();
try {
  for (const scene of SCENES.filter(({ name }) => !only || name === only)) {
    const shot = await capture(browser, scene);
    frame(shot, scene.name);
    frame(shot, `${scene.name}-light`, '--light');
    console.log(`${scene.name}.png`);
  }
} finally {
  await browser.close();
  home.close();
  server.kill();
  rmSync(shots, { recursive: true });
}
