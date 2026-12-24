// Draws crates/web/src/scene.rs in every browser and leaves the pictures in target/scene/.
import assert from 'node:assert/strict';
import { join } from 'node:path';
import { everywhere, publish, root } from './browsers.mjs';

const WIDTH = 920;
const HEIGHT = 680;
const page = `<!doctype html>
<link rel="stylesheet" href="http://goose.test/style.css">
<body class="web" style="background: linear-gradient(#e9efe6, #d5e2e8)"><canvas id="sheet"></canvas>
<script type="module">
  import init, { Scene } from './goose.js';
  await Promise.all([init(), ...['IBM Plex Sans Variable', 'Sedgwick Ave Display'].map((f) => document.fonts.load('20px "' + f + '"'))]);
  const scene = new Scene(document.getElementById('sheet'), innerWidth, innerHeight, devicePixelRatio);
  await Promise.all(scene.draw().map(async (name) => {
    const file = await fetch('/' + name + '.webp');
    scene.picture(name, await createImageBitmap(await file.blob()));
  }));
  scene.draw();
  window.scene = scene;
</script>`;

// The colour in the middle of a few pixels around a point.
const look = (points) => {
  const at = (canvas, x, y) => [...canvas.getContext('2d').getImageData((x * canvas.width) / innerWidth, (y * canvas.height) / innerHeight, 1, 1).data];
  return [...points.map(([x, y]) => at(document.getElementById('sheet'), x, y)), at(document.querySelector('.glow'), 650, 310)];
};

const near = (seen, wanted, name) => seen.forEach((c, i) => assert.ok(Math.abs(c - wanted[i]) <= 6, `${name}: ${seen} instead of ${wanted}`));

everywhere('the canvas can do everything she asks of it', async (browser, name) => {
  for (const scale of [1, 2]) {
    const context = await browser.newContext({ viewport: { width: WIDTH, height: HEIGHT }, deviceScaleFactor: scale });
    await publish(context, 'http://goose.test', join(root, 'src'), {});
    await publish(context, 'http://goose.test/scene', join(root, 'target'), { '/scene/index.html': page });
    const tab = await context.newPage();
    const errors = [];
    tab.on('pageerror', (e) => errors.push(e));
    await tab.goto('http://goose.test/scene/');
    await tab.waitForFunction(() => window.scene);
    await tab.screenshot({ path: join(root, `target/scene/${name}-${scale}x.png`) });
    assert.deepEqual(errors, []);

    const seen = await tab.evaluate(look, [[270, 310], [300, 340], [335, 345], [150, 310], [180, 340], [220, 380], [390, 310], [425, 345], [405, 340], [650, 310], [495, 330], [225, 181], [225, 268], [752, 350]]);
    const names = ['below the hole', 'in the hole', 'beside the hole', 'the first of two', 'where the two overlap', 'the second of two', 'faded ink', 'cut out twice', 'cut out by half', 'below the light', 'outside the clip', 'the top of a gradient', 'its bottom', 'a red goose', 'a light behind everything'];
    const wanted = [
      [143, 195, 216, 255],
      [143, 195, 216, 255],
      [252, 196, 25, 255],
      [209, 52, 43, 128],
      [143, 195, 216, 128],
      [143, 195, 216, 128],
      [35, 33, 29, 153],
      [0, 0, 0, 0],
      [35, 33, 29, 77],
      [0, 0, 0, 0],
      [0, 0, 0, 0],
      [143, 195, 216, 255],
      [207, 226, 193, 255],
      [212, 20, 10, 255],
      [143, 195, 216, 255],
    ];
    seen.forEach((colour, i) => near(colour, wanted[i], names[i]));
    await context.close();
  }
});
