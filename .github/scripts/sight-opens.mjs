// Asks the installed goose for a look at a window, the way a brain does, and fails unless
// KnightSight opens for it. On Linux run it under xvfb-run and in a dbus-run-session.
//
//   node sight-opens.mjs <command>...
import { spawn } from 'node:child_process';
import { connect } from 'node:net';
import { createInterface } from 'node:readline';
import { setTimeout as wait } from 'node:timers/promises';

const [command, ...args] = process.argv.slice(2);
const goose = spawn(command, [...args, '--sight'], { stdio: ['pipe', 'pipe', 'inherit'] });
const lines = createInterface({ input: goose.stdout })[Symbol.asyncIterator]();
let id = 0;

async function ask(method, params) {
  goose.stdin.write(`${JSON.stringify({ jsonrpc: '2.0', id: ++id, method, params })}\n`);
  const { value, done } = await lines.next();
  if (done) throw new Error(`${command} hung up at ${method}`);
  console.log(value);
  return JSON.parse(value).result;
}

const listens = () =>
  new Promise((done) => {
    const socket = connect(47613, '127.0.0.1', () => done(true));
    socket.on('error', () => done(false)).on('connect', () => socket.end());
  });

setTimeout(() => {
  console.error('no answer after two minutes');
  process.exit(1);
}, 120_000);

await ask('initialize', { protocolVersion: '2025-06-18', capabilities: {}, clientInfo: { name: 'check', version: '1' } });
const { tools } = await ask('tools/list');
if (!tools.some((tool) => tool.name === 'look')) throw new Error('there is no tool to look with');
const { content } = await ask('tools/call', { name: 'look', arguments: {} });
if (!content[0].text.includes('Start sharing')) throw new Error('she does not say what the person has to do');
goose.stdin.end();

// It has to outlive the server that started it.
await new Promise((done) => goose.once('exit', done));
for (let i = 0; !(await listens()); i++) {
  if (i === 30) throw new Error('KnightSight does not listen');
  await wait(1000);
}
console.log('KnightSight is open');
// The sandbox of a Flatpak holds on to the pipes for as long as KnightSight runs.
process.exit();
