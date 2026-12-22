import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { test } from 'node:test';
import { fileURLToPath } from 'node:url';
import WebSocket from 'ws';

const PORT = 5197;

async function serve(t, env) {
  const inherited = Object.fromEntries(Object.entries(process.env).filter(([name]) => !name.startsWith('GOOSE_')));
  const server = spawn(process.execPath, [fileURLToPath(new URL('../web/serve.mjs', import.meta.url)), '--agent'], {
    env: { ...inherited, PORT, ...env },
    stdio: ['ignore', 'pipe', 'inherit'],
  });
  t.after(() => server.kill());
  await once(server.stdout, 'data');
}

const getsIn = (host, origin) =>
  new Promise((resolve) => {
    const socket = new WebSocket(`ws://localhost:${PORT}/agent`, { origin, headers: { host } });
    socket.on('open', () => {
      socket.close();
      resolve(true);
    });
    socket.on('error', () => resolve(false));
  });

test('with a password the goose answers under every address she is opened at', async (t) => {
  await serve(t, { GOOSE_PASSWORD: 'quack' });
  assert.equal(await getsIn('nas.local:5173', 'http://nas.local:5173'), true);
  assert.equal(await getsIn('goose.example.com', 'https://goose.example.com'), true);
  assert.equal(await getsIn('nas.local:5173', 'https://elsewhere.example'), false);
  assert.equal(await getsIn('nas.local:5173', 'null'), false);
});

test('without a password only the page on localhost gets through', async (t) => {
  await serve(t, {});
  assert.equal(await getsIn(`localhost:${PORT}`, `http://localhost:${PORT}`), true);
  assert.equal(await getsIn('elsewhere.example', 'http://elsewhere.example'), false);
});

test('a set address is the only one', async (t) => {
  await serve(t, { GOOSE_PASSWORD: 'quack', GOOSE_URL: 'https://goose.example.com/' });
  assert.equal(await getsIn('127.0.0.1:5173', 'https://goose.example.com'), true);
  assert.equal(await getsIn('nas.local:5173', 'http://nas.local:5173'), false);
});
