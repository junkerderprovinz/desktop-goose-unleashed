import assert from 'node:assert/strict';
import { existsSync, mkdtempSync, readFileSync, rmSync, symlinkSync, writeFileSync } from 'node:fs';
import { createServer } from 'node:http';
import { tmpdir } from 'node:os';
import { join } from 'node:path';
import { after, test } from 'node:test';
import { fileURLToPath } from 'node:url';
import { AGENTS } from '../src/brain/catalog.js';
import { greet, knock, models, work } from '../src/brain/index.js';
import { inside, words } from '../src/brain/paths.js';
import { host } from '../web/host.mjs';

const file = (name) => fileURLToPath(new URL(name, import.meta.url));
const FAKE = `node "${file('fake-acp.mjs')}"`;
const folder = mkdtempSync(join(tmpdir(), 'goose-'));
after(() => rmSync(folder, { recursive: true, force: true, maxRetries: 20, retryDelay: 100 }));

// Runs a task to its end and returns everything the page would have heard.
function play(task, answer = () => true, on = host) {
  return new Promise((resolve) => {
    const heard = [];
    const ui = Object.fromEntries(['step', 'stepDone', 'say'].map((name) => [name, (...args) => heard.push([name, ...args])]));
    ui.confirm = async (id, action) => {
      heard.push(['confirm', id, action]);
      return answer(id, action);
    };
    ui.done = (how) => resolve({ heard, how, asked: heard.filter(([name]) => name === 'confirm').length });
    work({ ask: 'always', folder, tools: [], prompt: 'Write a list', ...task }, on, ui);
  });
}

const fake = (behaviour, profile = {}) => {
  AGENTS.fake = { asks: 'all', env: { FAKE: JSON.stringify(behaviour) }, ...profile };
  return { id: 1, client: 'fake', command: FAKE };
};

test('an ACP agent asks, and a yes counts once only', async () => {
  const { heard, how } = await play({ brain: fake({}) });
  assert.deepEqual(heard[0], ['say', 'Let me write.']);
  assert.equal(heard[2][2].title, 'Write list.txt');
  assert.deepEqual(heard.at(-1), ['stepDone', 'c1', { failed: false, unasked: false }]);
  assert.equal(JSON.parse(how.text).picked, 'once');
});

test('a no reaches the ACP agent', async () => {
  const { heard, how } = await play({ brain: fake({}) }, () => false);
  assert.equal(JSON.parse(how.text).picked, 'no');
  assert.equal(heard.at(-1)[2].failed, true);
});

test('an ACP agent is put into its strict mode first', async () => {
  const { how } = await play({ brain: fake({ modes: ['auto', 'ask'] }, { mode: 'ask' }) });
  assert.equal(JSON.parse(how.text).mode, 'ask');
});

test('an ACP agent without the strict mode gets no task', async () => {
  const { heard, how } = await play({ brain: fake({ modes: ['auto'] }, { mode: 'ask' }) });
  assert.equal(how.problem, 'noLeash');
  assert.deepEqual(heard, []);
});

test('a change nobody was asked about is marked', async () => {
  const { heard } = await play({ brain: fake({ unasked: true }) });
  assert.equal(heard.at(-1)[2].unasked, true);
});

test('reading in the work folder passes when only changes are asked about', async () => {
  const brain = fake({ kind: 'read' });
  assert.equal((await play({ brain, ask: 'changes' })).asked, 0);
  assert.equal((await play({ brain, ask: 'always' })).asked, 1);
  assert.equal((await play({ brain: fake({ kind: 'edit' }), ask: 'changes' })).asked, 1);
});

test('an ACP agent off the leash works without a question, and nothing is marked', async () => {
  const { heard, asked: questions, how } = await play({ brain: fake({}), ask: 'never' }, () => false);
  assert.equal(questions, 0);
  assert.equal(JSON.parse(how.text).picked, 'once');
  assert.deepEqual(heard.at(-1), ['stepDone', 'c1', { failed: false, unasked: false }]);
  assert.equal((await play({ brain: fake({ unasked: true }), ask: 'never' })).heard.at(-1)[2].unasked, false);
});

test('a question shows what an ACP agent is up to, however it tells', async () => {
  const detail = async (shown) => (await play({ brain: fake({ shown }) })).heard.find(([name]) => name === 'confirm')[2].detail;
  const text = (t) => ({ type: 'content', content: { type: 'text', text: t } });
  assert.equal(await detail({ rawInput: { command: ['rm', 'list.txt'] } }), 'rm list.txt');
  assert.equal(await detail({ content: [{ type: 'diff', path: 'list.txt', newText: 'milk' }] }), 'milk');
  assert.equal(await detail({ content: [text('rm list.txt'), text('in the work folder')] }), 'rm list.txt\nin the work folder');
  assert.equal(await detail({ rawInput: { path: 'list.txt', content: 'milk', lines: [1, 2] } }), 'path: list.txt\ncontent: milk\nlines: [1,2]');
});

test('reading outside of the work folder is asked about, and so is reading who knows where', async () => {
  const outside = (key) => fake({ kind: 'read', nowhere: true, shown: { rawInput: { [key]: join(tmpdir(), 'secret.txt') } } });
  assert.equal((await play({ brain: outside('file_path'), ask: 'changes' })).asked, 1);
  assert.equal((await play({ brain: outside('target'), ask: 'changes' })).asked, 1);
});

test('an ACP agent that stops after a no has not failed', async () => {
  assert.deepEqual((await play({ brain: fake({ sulks: true }) }, () => false)).how, { text: '' });
  assert.equal((await play({ brain: fake({ sulks: true, unasked: true, kind: 'read' }) })).how.problem, 'ended');
});

test('an ACP agent that is too old or not signed in says so', async () => {
  assert.equal((await play({ brain: fake({ version: '1.0.81' }, { atLeast: '1.0.105' }) })).how.problem, 'tooOld');
  assert.equal((await play({ brain: fake({ version: '1.1.0' }, { atLeast: '1.0.105' }) })).how.problem, undefined);
  assert.equal((await play({ brain: fake({ locked: true }) })).how.problem, 'signIn');
});

test('tools reach the ACP agent, with their key', async () => {
  const tools = [{ id: 'k', client: 'server', name: 'My notes', address: 'http://notes/mcp' }, { client: 'program', name: 'w', command: 'node "my tool.js" -x' }];
  const { how } = await play({ brain: fake({}), tools }, () => true, { ...host, secret: async (id) => (id === 'k' ? 'sesame' : undefined) });
  const [notes, own] = JSON.parse(how.text).servers;
  assert.deepEqual(notes, { type: 'http', name: 'My-notes', url: 'http://notes/mcp', headers: [{ name: 'Authorization', value: 'Bearer sesame' }] });
  assert.deepEqual(own.args.slice(-2), ['my tool.js', '-x']);
});

test('a tool started for the ACP agent brings its environment along', async () => {
  const tools = [{ id: 't', client: 'found', name: 'n', command: 'node notes.js', env: { VAULT: 'home' }, asks: [{ name: 'VAULT' }, { name: 'TOKEN', secret: true }] }];
  const { how } = await play({ brain: fake({}), tools }, () => true, { ...host, secret: async (id) => (id === 't:TOKEN' ? 'sesame' : undefined) });
  assert.deepEqual(JSON.parse(how.text).servers[0].env, [{ name: 'VAULT', value: 'home' }, { name: 'TOKEN', value: 'sesame' }]);
});

test('greet names the agent, or says that nobody is there', async () => {
  assert.equal(await greet(fake({}), folder, host), 'Fake 1.2.3');
  await assert.rejects(greet({ id: 1, client: 'own', command: 'no-such-goose' }, folder, host), { id: 'notHere' });
});

// A model server that answers with the prepared messages, one after the other.
const asked = [];
let script = [];
const server = createServer((req, res) => {
  let body = '';
  req.on('data', (d) => (body += d)).on('end', () => {
    if (req.headers.authorization === 'Bearer wrong') return res.writeHead(401).end('{}');
    if (req.url === '/v1/models') return res.end(JSON.stringify({ data: [{ id: 'small' }, { id: 'big' }] }));
    asked.push(JSON.parse(body));
    const next = script.shift();
    if (next.status) return res.writeHead(next.status).end(JSON.stringify({ error: { message: next.error } }));
    res.end(JSON.stringify({ choices: [{ message: { role: 'assistant', ...next } }] }));
  });
});
await new Promise((r) => server.listen(0, '127.0.0.1', r));
after(() => server.close());
const local = { id: 2, client: 'ollama', address: `http://127.0.0.1:${server.address().port}/v1/`, model: '' };
const call = (name, input) => ({ content: null, tool_calls: [{ id: `id-${name}`, type: 'function', function: { name, arguments: JSON.stringify(input) } }] });
const answered = () => asked.at(-1).messages.at(-1).content;

test('a model writes a file after a yes, and nothing after a no', async () => {
  script = [call('write_file', { path: 'yes.txt', content: 'milk' }), { content: 'Done.' }];
  assert.deepEqual((await play({ brain: local })).how, { text: 'Done.' });
  assert.equal(readFileSync(join(folder, 'yes.txt'), 'utf8'), 'milk');
  assert.equal(asked.at(-1).model, 'small');

  script = [call('write_file', { path: 'no.txt', content: 'milk' }), { content: 'Fine.' }];
  await play({ brain: local }, () => false);
  assert.equal(existsSync(join(folder, 'no.txt')), false);
  assert.match(answered(), /declined/);
});

test('a model reads in the work folder unasked, and outside of it only after a yes', async () => {
  writeFileSync(join(folder, 'in.txt'), 'inside');
  script = [call('read_file', { path: 'in.txt' }), call('read_file', { path: '../out.txt' }), { content: '' }];
  assert.equal((await play({ brain: local, ask: 'changes' })).asked, 1);
});

test('a link that leads out of the work folder is asked about', async (t) => {
  const elsewhere = mkdtempSync(join(tmpdir(), 'goose-'));
  t.after(() => rmSync(elsewhere, { recursive: true }));
  writeFileSync(join(elsewhere, 'secret.txt'), 'outside');
  symlinkSync(elsewhere, join(folder, 'link'), 'junction');
  script = [call('read_file', { path: 'link/secret.txt' }), call('list_files', { path: 'link' }), { content: '' }];
  assert.equal((await play({ brain: local, ask: 'changes' })).asked, 2);
  const brain = fake({ kind: 'read', nowhere: true, shown: { rawInput: { path: join(folder, 'link', 'secret.txt') } } });
  assert.equal((await play({ brain, ask: 'changes' })).asked, 1);
});

test('a model off the leash writes and leaves the work folder without a question', async () => {
  const outside = join(folder, '..', 'goose-out.txt');
  writeFileSync(outside, 'outside');
  script = [call('write_file', { path: 'free.txt', content: 'milk' }), call('read_file', { path: outside }), { content: '' }];
  assert.equal((await play({ brain: local, ask: 'never' }, () => false)).asked, 0);
  rmSync(outside);
  assert.equal(readFileSync(join(folder, 'free.txt'), 'utf8'), 'milk');
  assert.equal(answered(), 'outside');
});

test('a brain hears whether the user approves its actions', async () => {
  const told = async (ask) => {
    script = [{ content: '' }];
    await play({ brain: local, ask });
    return asked.at(-1).messages[0].content;
  };
  assert.match(await told('changes'), /approves/);
  const free = await told('never');
  assert.doesNotMatch(free, /approves/);
  assert.match(free, /Nobody checks/);
});

test('a brain hears that its answer lands in a small speech bubble', async () => {
  script = [{ content: '' }];
  await play({ brain: local });
  assert.match(asked.at(-1).messages[0].content, /speech bubble/);
});

test('the goose is told to talk back, and the ghost to be polite', async () => {
  const told = async (helper) => {
    script = [{ content: '' }];
    await play({ brain: local, helper });
    return asked.at(-1).messages[0].content;
  };
  assert.match(await told('goose'), /grumble/);
  const ghost = await told('booh');
  assert.match(ghost, /polite/);
  assert.doesNotMatch(ghost, /grumble/);
});

test('a command runs in the work folder and tells how it ended', async () => {
  script = [call('run_command', { command: 'echo quack; exit 3' }), { content: 'ok' }];
  await play({ brain: local });
  assert.match(answered(), /quack\s+\[exit code 3\]/);
});

test('a command does not see the password of the server', async (t) => {
  process.env.GOOSE_PASSWORD = 'quack';
  t.after(() => delete process.env.GOOSE_PASSWORD);
  script = [call('run_command', { command: 'node -p "process.env.GOOSE_PASSWORD"' }), { content: 'ok' }];
  await play({ brain: local });
  assert.match(answered(), /undefined\s+\[exit code 0\]/);
});

test('a model uses a tool from the toolbox', async () => {
  script = [call('sky__weather', { town: 'Ulm' }), { content: 'Take an umbrella.' }];
  const { heard } = await play({ brain: local, tools: [{ client: 'program', name: 'sky', command: `node "${file('fake-mcp.mjs')}"` }] });
  assert.equal(heard[0][2].title, 'sky: weather');
  assert.equal(answered(), 'Rain in Ulm');
});

test('a tool sees what was typed in for it', async () => {
  script = [call('sky__weather', { town: 'Ulm' }), { content: '' }];
  const tool = { client: 'found', name: 'sky', command: `node "${file('fake-mcp.mjs')}"`, env: { SKY: 'Snow' }, asks: [{ name: 'SKY' }] };
  await play({ brain: local, tools: [tool] });
  assert.equal(answered(), 'Snow in Ulm');
});

test('knock tells what a tool server offers, or that it is gone', async () => {
  assert.deepEqual(await knock({ client: 'program', command: `node "${file('fake-mcp.mjs')}"` }, folder, host), ['weather']);
  await assert.rejects(knock({ client: 'program', command: 'no-such-tool' }, folder, host), { id: 'toolGone' });
});

test('knock tells when a tool server wants another key', async () => {
  const address = local.address.replace('/v1/', '/mcp');
  await assert.rejects(knock({ id: 5, client: 'server', address }, folder, { ...host, secret: async () => 'wrong' }), { id: 'badKey' });
});

test('a model that knows no tools still answers', async () => {
  script = [{ status: 400, error: 'small does not support tools' }, { content: 'Honk.' }];
  assert.equal((await play({ brain: local })).how.text, 'Honk.');
  assert.equal(asked.at(-1).tools, undefined);
});

test('a wrong key and an empty address say so', async () => {
  assert.deepEqual(await models(local, host), ['small', 'big']);
  await assert.rejects(models({ ...local, key: 'wrong' }, host), { id: 'badKey' });
  await assert.rejects(models({ ...local, address: 'http://127.0.0.1:1' }, host), { id: 'noAnswer' });
});

test('paths stay inside only when they really do', () => {
  assert.ok(inside('D:\\Goose', 'd:/goose/a.txt'));
  assert.ok(inside('/work', 'sub/../a'));
  assert.ok(!inside('/work', '../a'));
  assert.ok(!inside('/work', '/work-2/a'));
  assert.deepEqual(words(`node "my tool.js" --a='b c'`), ['node', 'my tool.js', '--a=b c']);
});
