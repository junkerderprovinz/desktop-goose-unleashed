import assert from 'node:assert/strict';
import { spawn } from 'node:child_process';
import { once } from 'node:events';
import { connect } from 'node:net';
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

// Sends what no browser would, and reports the first thing that comes back.
async function sends(...parts) {
  const socket = connect(PORT, 'localhost').on('error', () => {});
  const answers = [];
  for (const part of parts) {
    socket.write(part);
    answers.push(await Promise.race([once(socket, 'data'), once(socket, 'close')]));
  }
  socket.destroy();
  return String(answers[0][0]);
}

test('nobody can stop the server with a broken request', async (t) => {
  await serve(t, { GOOSE_PASSWORD: 'quack' });
  assert.match(await sends('GET /% HTTP/1.1\r\nHost: nas\r\n\r\n'), /^HTTP\/1.1 404/);
  const nonce = Buffer.alloc(16).toString('base64');
  const upgrade = `GET /agent HTTP/1.1\r\nHost: nas\r\nOrigin: http://nas\r\nUpgrade: websocket\r\nConnection: Upgrade\r\nSec-WebSocket-Version: 13\r\nSec-WebSocket-Key: ${nonce}\r\n\r\n`;
  assert.match(await sends(upgrade, Buffer.from([0xff, 0x80, 0, 0, 0, 0])), /^HTTP\/1.1 101/);
  assert.equal((await fetch(`http://localhost:${PORT}/`)).status, 200);
});
