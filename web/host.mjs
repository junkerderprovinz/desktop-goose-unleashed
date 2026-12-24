import { spawn } from 'node:child_process';
import { mkdir, readFile, readdir, realpath, writeFile } from 'node:fs/promises';
import { dirname, join, resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { describe } from './system.mjs';

const windows = process.platform === 'win32';
const KEYS = resolve(process.env.GOOSE_DATA ?? '.', 'goose-keys.json');

// The program runs under a shell, and killing only the shell would leave the program running.
function killTree(child) {
  if (child.exitCode !== null || child.signalCode !== null) return;
  if (windows) return spawn('taskkill', ['/PID', child.pid, '/T', '/F'], { windowsHide: true, stdio: 'ignore' });
  try {
    process.kill(-child.pid);
  } catch {
    // It ended in the meantime.
  }
}

function open({ line, dir, env, shell }) {
  const options = { cwd: dir, env: { ...process.env, ...env }, windowsHide: true, detached: !windows };
  // What a command prints goes to the model, so the password of the page stays here.
  delete options.env.GOOSE_PASSWORD;
  if (shell && windows) return spawn('powershell', ['-NoProfile', '-NonInteractive', '-Command', line], options);
  return spawn(line, { ...options, shell: true });
}

async function keys() {
  try {
    return JSON.parse(await readFile(KEYS, 'utf8'));
  } catch {
    return {};
  }
}

export async function keep(id, value) {
  const all = await keys();
  if (value) all[id] = value;
  else delete all[id];
  await mkdir(dirname(KEYS), { recursive: true });
  await writeFile(KEYS, JSON.stringify(all), { mode: 0o600 });
}

// This machine, as src/brain/index.js wants it.
export const host = {
  async prepare(folder) {
    const dir = resolve(folder || 'goose-work');
    await mkdir(dir, { recursive: true });
    return { dir, about: describe(dir), windows };
  },
  spawn: (what, on) =>
    new Promise((done, reject) => {
      const child = open(what);
      child.on('error', reject);
      child.on('spawn', () =>
        done({
          send: (text) => child.stdin.write(`${text}\n`),
          close: () => child.stdin.end(),
          stop: () => killTree(child),
        }),
      );
      // A program that quits early breaks the pipe, and its exit already tells.
      child.stdin.on('error', () => {});
      createInterface({ input: child.stdout }).on('line', on.line);
      createInterface({ input: child.stderr }).on('line', on.err ?? ((l) => console.error(l)));
      child.on('close', (code) => on.exit(code));
    }),
  async request({ url, method, headers, body }) {
    const res = await fetch(url, { method, headers, body, redirect: 'manual' });
    return { status: res.status, headers: Object.fromEntries(res.headers), text: await res.text() };
  },
  read: (path) => readFile(path, 'utf8'),
  write: async (path, text) => {
    await mkdir(dirname(path), { recursive: true });
    await writeFile(path, text);
  },
  list: async (path) => (await readdir(path, { withFileTypes: true })).map((f) => (f.isDirectory() ? join(f.name, '/') : f.name)),
  real: (path) => realpath(path).catch(() => null),
  secret: async (id) => (await keys())[id],
};
