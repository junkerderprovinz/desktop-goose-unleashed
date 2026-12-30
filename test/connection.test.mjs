import assert from 'node:assert/strict';
import { test } from 'node:test';
import { isMissing, seal, withEmail } from '../settings/connection.js';
import { mailServers } from '../settings/mail.js';

const cloud = { id: 'openai', group: 'key', fields: { key: '', model: '' } };
const own = { id: 'server', group: 'mcp', fields: { address: 'https://', key: '' } };
const ask = (more) => ({ asks: [{ name: 'TOKEN', required: true, ...more }], env: {} });

test('a cloud model needs its key and its model', () => {
  assert.equal(isMissing(cloud, { key: 'k', model: '' }), true);
  assert.equal(isMissing(cloud, { key: ' ', model: 'm' }), true);
  assert.equal(isMissing(cloud, { key: 'k', model: 'm' }), false);
});

test('a server needs more than https:// but no key', () => {
  assert.equal(isMissing(own, { address: 'https://', key: '' }), true);
  assert.equal(isMissing(own, { address: 'https://example.com', key: '' }), false);
});

test('a connection being edited already has its key', () => {
  assert.equal(isMissing(cloud, { model: 'm' }, { id: 1 }), false);
});

test('a tool gets everything it requires', () => {
  const kind = { id: 'found', fields: { command: '' } };
  assert.equal(isMissing(kind, { command: 'npx x', ...ask() }), true);
  assert.equal(isMissing(kind, { command: 'npx x', ...ask(), env: { TOKEN: 'a' } }), false);
  assert.equal(isMissing(kind, { command: 'npx x', ...ask({ secret: true }) }), true);
  assert.equal(isMissing(kind, { command: 'npx x', ...ask({ secret: true }), secrets: { TOKEN: 'a' } }), false);
  assert.equal(isMissing(kind, { command: 'npx x', ...ask({ secret: true }) }, { id: 1 }), false);
});

test('the mail servers follow from the address', () => {
  assert.deepEqual(mailServers('goose@gmx.de'), { imap: 'imap.gmx.net', smtp: 'mail.gmx.net' });
  assert.deepEqual(mailServers('goose@Honk.example'), { imap: 'imap.honk.example', smtp: 'smtp.honk.example' });
  assert.deepEqual(mailServers('goose'), { imap: '', smtp: '' });
});

test('the mail servers follow the address until somebody corrects them', () => {
  const first = withEmail({ email: '', imap: '', smtp: '' }, 'me@example.com');
  assert.deepEqual(first, { email: 'me@example.com', imap: 'imap.example.com', smtp: 'smtp.example.com' });
  const corrected = withEmail({ ...first, smtp: 'mail.example.com' }, 'me@gmail.com');
  assert.deepEqual(corrected, { email: 'me@gmail.com', imap: 'imap.gmail.com', smtp: 'mail.example.com' });
});

test('secrets go into the safe and never into the store', () => {
  const { item, safe } = seal(7, { client: 'found', command: 'npx x', key: 'k', secrets: { TOKEN: 't', OTHER: '' } });
  const { keptAt, ...rest } = item;
  assert.equal(typeof keptAt, 'number');
  assert.deepEqual(rest, { client: 'found', command: 'npx x', sealed: ['key', 'TOKEN'], id: 7 });
  assert.deepEqual(safe, [[7, 'k'], ['7:TOKEN', 't']]);
});

test('a new key changes the connection although the key is not in it', () => {
  const { item } = seal(7, { client: 'server', sealed: ['key'], keptAt: 1, key: 'other' });
  assert.notEqual(item.keptAt, 1);
  assert.equal(seal(7, { client: 'server', sealed: ['key'], keptAt: 1, key: '' }).item.keptAt, 1);
});

test('an edit without a new key remembers which ones were given', () => {
  const { item, safe } = seal(7, { client: 'server', sealed: ['key'], key: '' });
  assert.deepEqual(item, { client: 'server', sealed: ['key'], id: 7 });
  assert.deepEqual(safe, []);
});

test('a secret that is no longer wanted is taken out of the safe', () => {
  const { item, safe } = seal(7, { client: 'server', sealed: ['TOKEN'], key: '' }, ['key', 'TOKEN', 'OTHER']);
  assert.deepEqual(item.sealed, ['TOKEN']);
  assert.deepEqual(safe, [[7, ''], ['7:OTHER', '']]);
  assert.equal('sealed' in seal(7, { client: 'server', sealed: [], key: '' }, ['key']).item, false);
});
