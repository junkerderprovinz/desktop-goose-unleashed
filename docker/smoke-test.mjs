// Talks to a running container the way the page does. The container needs
// GOOSE_PASSWORD=honk.
//
//     docker exec -i <container> node --input-type=module < docker/smoke-test.mjs
import assert from 'node:assert/strict';
import { randomBytes } from 'node:crypto';
import { once } from 'node:events';
import { get } from 'node:http';

const HERE = 'http://localhost:5173';
const page = await fetch(`${HERE}/`);
assert.match(await page.text(), /<body data-agent>/);
for (const file of ['settings/settings.js', 'ui/ui.js', 'words/en.json', 'wasm/goose_bg.wasm']) {
  assert.equal((await fetch(`${HERE}/${file}`)).status, 200, file);
}
assert.equal((await fetch(`${HERE}/sounds/own/march.json`)).status, 404);

async function say(password, answer) {
  const socket = new WebSocket('ws://localhost:5173/agent', { headers: { origin: HERE } });
  await once(socket, 'open');
  socket.send(password);
  const [heard] = await once(socket, answer);
  socket.close();
  return heard;
}
assert.equal((await say('honk', 'message')).data, 'open');
assert.equal((await say('quack', 'close')).code, 4401);

const headers = {
  connection: 'upgrade',
  upgrade: 'websocket',
  'sec-websocket-version': '13',
  'sec-websocket-key': randomBytes(16).toString('base64'),
  origin: 'http://example.com',
};
const [stranger] = await once(get(`${HERE}/agent`, { headers }), 'response');
assert.equal(stranger.statusCode, 401);

console.log('the goose answers, and only behind her password');
process.exit(0);
