import { execSync } from 'node:child_process';
import { readFile } from 'node:fs/promises';
import { createRequire } from 'node:module';
import { extname, join } from 'node:path';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';

// Playwright with its browsers is too big to come with the other packages, so the global one is used.
const global = createRequire(join(execSync('npm root -g', { encoding: 'utf8' }).trim(), 'x.js'));
const playwright = global('playwright-core');
const types = { '.html': 'text/html', '.js': 'text/javascript', '.css': 'text/css', '.webp': 'image/webp', '.wasm': 'application/wasm' };

export const root = fileURLToPath(new URL('../../', import.meta.url));

/** Runs a test once in every browser. */
export function everywhere(name, run) {
  for (const browser of ['firefox', 'chromium']) {
    test(`${name} (${browser})`, async (t) => {
      const running = await playwright[browser].launch();
      t.after(() => running.close());
      await run(running, browser);
    });
  }
}

/** Answers requests for a site from a folder, with `instead` for the pages that differ. */
export async function publish(context, site, folder, instead = {}) {
  await context.route(`${site}/**`, async (route) => {
    const path = new URL(route.request().url()).pathname;
    const name = path.endsWith('/') ? `${path}index.html` : path;
    const contentType = types[extname(name)] ?? 'application/octet-stream';
    try {
      await route.fulfill({ contentType, body: instead[name] ?? (await readFile(join(folder, name))) });
    } catch {
      await route.fulfill({ status: 404 });
    }
  });
}
