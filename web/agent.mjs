import { spawn } from 'node:child_process';
import { createHash, timingSafeEqual } from 'node:crypto';
import { mkdirSync, writeFileSync } from 'node:fs';
import { resolve } from 'node:path';
import { createInterface } from 'node:readline';
import { describe } from './system.mjs';

// The same line the desktop app starts, see AGENT_ARGS in src-tauri/src/main.rs.
const LINE =
  process.env.GOOSE_AGENT ??
  'claude -p --input-format stream-json --output-format stream-json --verbose ' +
    '--permission-mode default --permission-prompt-tool stdio --setting-sources project,local ' +
    '--append-system-prompt-file .goose-system.md';

const windows = process.platform === 'win32';
const FINISHED = 1000;
const LOCKED = 4401;

const digest = (text) => createHash('sha256').update(text).digest();
const password = digest(process.env.GOOSE_PASSWORD ?? '');

// The agent runs under a shell, and killing only the shell would leave the agent running.
function killTree(child) {
  if (child.exitCode !== null || child.signalCode !== null) return;
  if (windows) spawn('taskkill', ['/PID', child.pid, '/T', '/F'], { windowsHide: true, stdio: 'ignore' });
  else process.kill(-child.pid);
}

// One socket is one task. The first message is the password, the others are the lines
// on the agent's stdin and stdout.
export function admit(socket) {
  socket.once('message', (given) => {
    if (timingSafeEqual(digest(given), password)) {
      socket.send('open');
      runAgent(socket);
    } else {
      setTimeout(() => socket.close(LOCKED), 1000);
    }
  });
}

function runAgent(socket) {
  mkdirSync('goose-work', { recursive: true });
  writeFileSync('goose-work/.goose-system.md', describe(resolve('goose-work')));
  const child = spawn(LINE, { shell: true, cwd: 'goose-work', detached: !windows, windowsHide: true, stdio: ['pipe', 'pipe', 'inherit'] });
  createInterface({ input: child.stdout }).on('line', (line) => socket.send(line));
  child.on('close', () => socket.close());
  // An agent that quits early breaks the pipe, and its exit already tells the page.
  child.stdin.on('error', () => {});
  socket.on('message', (line) => child.stdin.write(`${line}\n`));
  socket.on('close', (code) => {
    child.stdin.end();
    if (code === FINISHED) setTimeout(() => killTree(child), 5000).unref();
    else killTree(child);
  });
}
