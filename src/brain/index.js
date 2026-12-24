import { acp } from './acp.js';
import { AGENTS } from './catalog.js';
import { chat } from './chat.js';
import { claude } from './claude.js';
import { connect } from './mcp.js';
import { words } from './paths.js';
import { Problem, within } from './problem.js';
import { unfold } from './toolbox.js';

export { models } from './chat.js';
export { search } from './registry.js';

const PATIENCE = 60_000;

// host is the machine the work happens on:
//   prepare(folder)                 makes the work folder, returns { dir, about, windows }
//   spawn({ line, dir, env, shell }, { line, err, exit })  resolves to { send, close, stop }
//   request({ url, method, headers, body })  resolves to { status, headers, text } and follows no redirect
//   read(path), write(path, text), list(path)
//   real(path)                      the path with every link followed, or null when nothing is there
//   secret(id)                      the key kept for a connection
//
// ui hears about the work: step(id, action), stepDone(id, { failed, unasked }), say(text),
// confirm(id, action), which resolves to true or false, and done({ text }) or done({ problem }).

async function ready(entry, host) {
  return { ...entry, key: (await host.secret(entry.id)) ?? '' };
}

// Windows starts npx and its kind only through its shell.
async function pack(tool, host, windows) {
  const name = (tool.name || tool.client).replace(/[^\w-]+/g, '-');
  const { command: line, address, key, env } = await unfold(tool, host);
  if (!line) return { name, address, key };
  const [command, ...args] = windows ? ['cmd', '/c', ...words(line)] : words(line);
  return { name, command, args, env };
}

const APPROVED = 'The user approves every action, so you may work anywhere you can reach, not only in the work folder.';
const FREE =
  'Nobody checks your actions before they happen. You may work anywhere you can reach, but do only what the task calls for, ' +
  'and nothing that cannot be undone unless the task asks for exactly that.';

const BUBBLE =
  'Your words appear in a small speech bubble that shows plain text only. Use no Markdown and no tables, and keep an answer to a few sentences unless the user asks for more.';

const MANNERS = {
  goose:
    'You are a cheeky goose. Do every task well and completely, but grumble about it: one short, dry remark before you start and one when you are done. ' +
    'Tease the user, never insult them. Facts, warnings and what a command will change stay plain and exact, ' +
    'and whatever you write for others to read, such as files, mails and code, carries none of this.',
  booh: 'You are a small, polite ghost. Be kind and keep it short.',
};

function start(kind, { brain, folder, helper, name, tools = [], ...rest }, host, ui) {
  const profile = AGENTS[brain.client] ?? { protocol: 'chat' };
  const driver = { claude, chat }[profile.protocol] ?? acp;
  const cleanup = [];
  let stopped = false;
  const stop = () => {
    stopped = true;
    cleanup.splice(0).forEach((fn) => fn());
  };
  const onStop = (fn) => (stopped ? fn() : cleanup.push(fn));
  const result = (async () => {
    try {
      const place = await host.prepare(folder);
      place.about += `\n${rest.ask === 'never' ? FREE : APPROVED}\n\n${BUBBLE}\n`;
      if (MANNERS[helper]) place.about += `\n${MANNERS[helper]}\n`;
      if (name) place.about += `\nThe user calls you ${name}.\n`;
      const names = new Set();
      const packed = [];
      for (const tool of tools) {
        const one = await pack(tool, host, place.windows);
        while (names.has(one.name)) one.name += '-2';
        names.add(one.name);
        packed.push(one);
      }
      return await driver[kind]({ ...rest, brain: await ready(brain, host), tools: packed, profile, place, host, ui, onStop, stop });
    } finally {
      stop();
    }
  })();
  return { result, stop, stopped: () => stopped };
}

// Hands a task { brain, helper, name, ask, folder, tools, prompt } to its brain. The returned stop() ends it.
export function work(task, host, ui) {
  const job = start('work', task, host, task.ask === 'never' ? { ...ui, confirm: async () => true } : ui);
  let over = false;
  job.result.then(
    (text) => !over && ui.done({ text }),
    (e) => !over && ui.done({ problem: e.id ?? 'said', ...(e.id ? e.params : { text: String(e.message ?? e) }) }),
  );
  return {
    stop() {
      over = true;
      job.stop();
    },
  };
}

// Finds out whether a brain is there, without giving it anything to do.
export async function greet(brain, folder, host) {
  const job = start('greet', { brain, folder }, host);
  try {
    return await within(PATIENCE, job.result, new Problem('noAnswer', { address: brain.command || brain.address }));
  } finally {
    job.stop();
  }
}

// Opens a tool server and returns the names of what it offers.
export async function knock(tool, folder, host) {
  const gone = new Problem('toolGone', { name: tool.name || tool.command || tool.address });
  const { dir, windows } = await host.prepare(folder);
  const opening = connect(await pack(tool, host, windows), host, dir);
  opening.then((box) => box.close(), () => {});
  try {
    return (await within(PATIENCE, opening, gone)).tools.map((t) => t.name);
  } catch (e) {
    throw e.id === 'badKey' ? e : gone;
  }
}
