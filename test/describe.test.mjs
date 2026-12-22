import assert from 'node:assert/strict';
import { test } from 'node:test';

// The page's own modules look for the page while they load.
globalThis.window = {};
globalThis.document = { body: { dataset: {} } };
globalThis.localStorage = { getItem: () => null, setItem() {} };
globalThis.matchMedia = () => ({ matches: false, addEventListener() {} });
globalThis.BroadcastChannel = class {};
const { describe } = await import('../src/agent.js');

test('a question names the whole path and not only the file', () => {
  const input = { file_path: '/etc/cron.d/list.txt', content: 'milk' };
  assert.equal(describe({ tool: 'Write', input }).path, '/etc/cron.d/list.txt');
  assert.equal(describe({ title: 'Edit', path: '/etc/hosts', detail: 'x' }).path, '/etc/hosts');
});

test('a question about a page shows its whole address', () => {
  const url = 'https://example.com/?q=secret';
  assert.equal(describe({ tool: 'WebFetch', input: { url } }).detail, url);
});

test('a question about an unknown tool shows everything it gets', () => {
  assert.match(describe({ tool: 'mcp__mail__send', input: { to: 'someone@example.com' } }).detail, /"to": "someone@example.com"/);
});
