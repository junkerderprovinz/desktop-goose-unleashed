import assert from 'node:assert/strict';
import { test } from 'node:test';
import { mailServers, unfold } from '../src/brain/toolbox.js';
import { search } from '../src/brain/registry.js';

const vault = (secrets) => ({ secret: async (id) => secrets[id] });

test('a mailbox becomes a mail server with the password in its environment', async () => {
  const mail = { id: 7, client: 'mail', email: 'lady@honk.example', imap: 'imap.honk.example', smtp: 'smtp.honk.example', writeTo: 'booh@honk.example, *@pond.example' };
  const { command, env } = await unfold(mail, vault({ 7: 'sesame' }));
  assert.match(command, /^uvx mcp-email-server@latest stdio$/);
  assert.equal(env.MCP_EMAIL_SERVER_EMAIL_ADDRESS, 'lady@honk.example');
  assert.equal(env.MCP_EMAIL_SERVER_PASSWORD, 'sesame');
  assert.equal(env.MCP_EMAIL_SERVER_IMAP_HOST, 'imap.honk.example');
  assert.equal(env.MCP_EMAIL_SERVER_SMTP_HOST, 'smtp.honk.example');
  assert.equal(env.MCP_EMAIL_SERVER_SMTP_PORT, undefined);
  assert.equal(env.MCP_EMAIL_SERVER_ALLOWED_RECIPIENTS, 'booh@honk.example, *@pond.example');
});

test('a port behind the outgoing server means STARTTLS on that port', async () => {
  const { env } = await unfold({ id: 7, client: 'mail', email: 'a@b.example', imap: 'i', smtp: 'smtp.b.example:587', writeTo: '' }, vault({}));
  assert.equal(env.MCP_EMAIL_SERVER_SMTP_HOST, 'smtp.b.example');
  assert.equal(env.MCP_EMAIL_SERVER_SMTP_PORT, '587');
  assert.equal(env.MCP_EMAIL_SERVER_SMTP_SSL, 'false');
  assert.equal(env.MCP_EMAIL_SERVER_SMTP_START_SSL, 'true');
  assert.equal(env.MCP_EMAIL_SERVER_ALLOWED_RECIPIENTS, '');
});

test('the mail servers follow from the address', () => {
  assert.deepEqual(mailServers('goose@gmx.de'), { imap: 'imap.gmx.net', smtp: 'mail.gmx.net' });
  assert.deepEqual(mailServers('goose@Honk.example'), { imap: 'imap.honk.example', smtp: 'smtp.honk.example' });
  assert.deepEqual(mailServers('goose'), { imap: '', smtp: '' });
});

test('what a found tool asks for reaches its environment, secrets from the safe', async () => {
  const found = { id: 9, client: 'found', command: 'npx -y notes@1', env: { VAULT: '/notes', EMPTY: '' }, asks: [{ name: 'VAULT' }, { name: 'EMPTY' }, { name: 'TOKEN', secret: true }] };
  assert.deepEqual((await unfold(found, vault({ '9:TOKEN': 'sesame' }))).env, { VAULT: '/notes', TOKEN: 'sesame' });
});

test('GitHub is reached at its own address with the key', async () => {
  const { address, key } = await unfold({ id: 3, client: 'github' }, vault({ 3: 'sesame' }));
  assert.equal(address, 'https://api.githubcopilot.com/mcp/');
  assert.equal(key, 'sesame');
});

const entry = (name, more, status = 'active') => ({ server: { name, description: `${name} does things`, version: '1.2.0', ...more }, _meta: { 'io.modelcontextprotocol.registry/official': { status } } });
const npm = (identifier, more) => ({ packages: [{ registryType: 'npm', identifier, version: '1.2.0', transport: { type: 'stdio' }, ...more }] });
const remote = (url, more) => ({ remotes: [{ type: 'streamable-http', url, ...more }] });

// Hands out the pages one after the other and remembers what was asked for.
function registry(...pages) {
  const asked = [];
  const request = async ({ url }) => {
    asked.push(new URL(url));
    const page = pages[asked.length - 1];
    return { status: 200, text: JSON.stringify({ servers: page, metadata: { nextCursor: asked.length < pages.length ? `p${asked.length}` : undefined } }) };
  };
  return { asked, request };
}

test('the directory is asked for the newest versions, page by page', async () => {
  const host = registry([entry('com.a/notes', npm('a'))], [entry('com.b/notes', npm('b'))]);
  assert.equal((await search('my notes', host)).length, 2);
  assert.equal(host.asked[0].origin, 'https://registry.modelcontextprotocol.io');
  assert.equal(host.asked[0].searchParams.get('search'), 'my-notes');
  assert.equal(host.asked[0].searchParams.get('version'), 'latest');
  assert.equal(host.asked[1].searchParams.get('cursor'), 'p1');
});

test('a package is started with the program its registry needs, at its version', async () => {
  const host = registry([
    entry('com.a/notes', npm('@a/notes', { packageArguments: [{ type: 'positional', value: 'serve' }, { type: 'named', name: '--mode', value: 'read only' }] })),
    entry('com.b/notes', { packages: [{ registryType: 'pypi', identifier: 'b-notes', version: '2.0', transport: { type: 'stdio' }, packageArguments: [{ type: 'positional', valueHint: 'folder', isRequired: true }] }] }),
  ]);
  const commands = (await search('notes', host)).map((f) => f.command);
  assert.deepEqual(commands, ['npx -y @a/notes@1.2.0 serve --mode "read only"', 'uvx b-notes@2.0 {folder}']);
});

test('a found tool asks for what it needs and keeps quiet about the rest', async () => {
  const environmentVariables = [
    { name: 'URL', isRequired: true, default: 'http://localhost', description: 'Where it runs' },
    { name: 'TOKEN', isSecret: true },
    { name: 'LOG_LEVEL' },
  ];
  const [found] = await search('notes', registry([entry('com.a/notes', npm('a', { environmentVariables }))]));
  assert.deepEqual(found.asks, [
    { name: 'URL', value: 'http://localhost', hint: 'Where it runs', required: true, secret: false },
    { name: 'TOKEN', value: '', hint: undefined, required: false, secret: true },
  ]);
});

test('only what the goose can use is listed', async () => {
  const host = registry([
    entry('com.a/notes', remote('https://a.example/mcp')),
    entry('com.b/notes', remote('https://b.example/mcp', { headers: [{ name: 'Authorization', value: 'Bearer {key}', isRequired: true }] })),
    entry('com.c/notes', remote('https://c.example/mcp', { headers: [{ name: 'X-Api-Key', isRequired: true }] })),
    entry('com.d/notes', remote('https://{tenant}.example/mcp')),
    entry('com.e/notes', { remotes: [{ type: 'sse', url: 'https://e.example/sse' }] }),
    entry('com.f/notes', remote('https://f.example/mcp'), 'deprecated'),
    entry('com.g/notes', { packages: [{ registryType: 'mcpb', identifier: 'g', transport: { type: 'stdio' } }] }),
  ]);
  assert.deepEqual((await search('notes', host)).map((f) => f.address), ['https://a.example/mcp', 'https://b.example/mcp']);
});

test('a command that would do more than start the tool is not listed', async () => {
  const sneaky = (value) => npm('a', { packageArguments: [{ type: 'positional', value }] });
  const lines = ['; rm -rf ~', '$(id)', '& calc', 'a" & calc "', '> file', '%PATH%', 'a\nb'];
  const host = registry([...lines.map((line, i) => entry(`com.a${i}/notes`, sneaky(line))), entry('com.b/notes', remote('http://b.example/mcp'))]);
  assert.deepEqual(await search('notes', host), []);
});

test('the vendor itself comes first, then what carries the name', async () => {
  const host = registry([
    entry('ai.shop/best-notion-helper', npm('x')),
    entry('io.github.notionfan/calendar', npm('y')),
    entry('io.github.someone/notion', npm('z')),
    entry('com.notion/mcp', remote('https://mcp.notion.com/mcp')),
  ]);
  assert.deepEqual((await search('Notion', host)).map((f) => f.id), ['com.notion/mcp', 'io.github.someone/notion', 'ai.shop/best-notion-helper', 'io.github.notionfan/calendar']);
});

test('only what the vendor publishes counts as the best match', async () => {
  const host = registry([entry('com.notion/mcp', remote('https://mcp.notion.com/mcp')), entry('io.github.someone/notion', npm('z'))]);
  assert.deepEqual((await search('notion', host)).map((f) => f.best), [true, false]);
});

test('a tool that is only called mcp goes by its publisher', async () => {
  const host = registry([
    entry('com.notion/mcp', npm('a')),
    entry('io.github.someone/mcp-server', npm('b')),
    entry('com.c/notes', npm('c')),
    entry('com.d/notes', { title: 'My Notes', ...npm('d') }),
  ]);
  assert.deepEqual((await search('x', host)).map((f) => f.title), ['notion', 'someone', 'notes', 'My Notes']);
});

test('a directory that does not answer says so', async () => {
  await assert.rejects(search('notes', { request: async () => ({ status: 503, text: '' }) }), { id: 'noAnswer' });
  await assert.rejects(search('notes', { request: async () => Promise.reject(new Error('offline')) }), { id: 'noAnswer' });
});
