// Talks to a running container the way the page does. The container needs
// GOOSE_AGENT=cat and GOOSE_PASSWORD=honk.
//
//     docker exec -i -w /app <container> node --input-type=module < docker/smoke-test.mjs
import assert from 'node:assert/strict';
import { once } from 'node:events';
import { WebSocket } from 'ws';

const connect = (origin) => new WebSocket('ws://localhost:5173/agent', { origin });

const page = await fetch('http://localhost:5173/');
assert.match(await page.text(), /<body data-agent>/);
assert.equal((await fetch('http://localhost:5173/settings/settings.js')).status, 200);
assert.equal((await fetch('http://localhost:5173/sounds/own/honks.json')).status, 404);

const task = connect('http://localhost:5173');
await once(task, 'open');
task.send('honk');
assert.equal(String((await once(task, 'message'))[0]), 'open');
task.send('bread');
assert.equal(String((await once(task, 'message'))[0]), 'bread');
task.close(1000);

const guess = connect('http://localhost:5173');
await once(guess, 'open');
guess.send('quack');
assert.equal((await once(guess, 'close'))[0], 4401);

const stranger = connect('http://example.com');
const [error] = await once(stranger, 'error');
assert.match(error.message, /401/);

console.log('the goose answers, and only behind her password');
process.exit(0);
