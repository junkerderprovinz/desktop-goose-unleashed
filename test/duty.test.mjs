import assert from 'node:assert/strict';
import { beforeEach, test } from 'node:test';

const kept = new Map();
globalThis.localStorage = { getItem: (key) => kept.get(key) ?? null, setItem: (key, value) => kept.set(key, value), removeItem: (key) => kept.delete(key) };
const leaves = [];
globalThis.addEventListener = (_, leave) => leaves.push(leave);

/** Opens another page of hers. */
async function open() {
  const { onDuty } = await import(`../src/duty.js?${leaves.length}`);
  const leave = leaves.at(-1);
  const look = (hidden = false) => {
    globalThis.document = { hidden };
    return onDuty();
  };
  return { look, leave };
}

beforeEach(() => kept.clear());

test('of two pages only the first is on duty until it is closed', async () => {
  const [first, second] = [await open(), await open()];
  assert.deepEqual([first.look(), second.look(), first.look(), second.look()], [true, false, true, false]);
  second.leave();
  assert.deepEqual([first.look(), second.look()], [true, false]);
  first.leave();
  assert.deepEqual([second.look(), first.look()], [true, false]);
});

test('a page in sight takes over from a hidden one, but not the other way round', async () => {
  const [first, second] = [await open(), await open()];
  assert.deepEqual([first.look(true), second.look(true)], [true, false]);
  assert.equal(second.look(), true);
  assert.deepEqual([first.look(true), first.look()], [false, false]);
});

test('a page that was never closed properly is off duty after a while', async (t) => {
  t.mock.timers.enable({ apis: ['Date'], now: 1e12 });
  const [first, second] = [await open(), await open()];
  first.look(true);
  t.mock.timers.tick(100_000);
  assert.equal(second.look(true), false);
  t.mock.timers.tick(100_000);
  assert.equal(second.look(true), true);
});
