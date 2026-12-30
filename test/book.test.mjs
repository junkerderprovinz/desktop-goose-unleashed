import assert from 'node:assert/strict';
import { test } from 'node:test';

const kept = new Map();
let room = Infinity;
globalThis.localStorage = {
  getItem: (key) => kept.get(key) ?? null,
  removeItem: (key) => kept.delete(key),
  setItem(key, value) {
    const others = [...kept].filter(([other]) => other !== key).map(([, value]) => value.length);
    if (others.reduce((sum, size) => sum + size, value.length) > room) throw new Error('full');
    kept.set(key, value);
  },
};
const { book, keep, remember } = await import('../src/book.js');

test('the history of a page keeps the last two hundred exchanges until it is emptied', () => {
  for (let at = 0; at <= 200; at++) remember({ at });
  const history = book.read();
  assert.deepEqual([history.length, history[0].at, history.at(-1).at], [200, 1, 200]);
  book.clear();
  assert.deepEqual(book.read(), []);
});

test('a full storage lets go of the oldest exchanges', () => {
  remember({ at: 1 });
  remember({ at: 2 });
  room = JSON.stringify([{ at: 2 }, { at: 3 }]).length;
  remember({ at: 3 });
  assert.deepEqual(book.read(), [{ at: 2 }, { at: 3 }]);
});

test('anything else that has to be kept makes the oldest exchanges go as well', () => {
  room = Infinity;
  book.clear();
  for (const at of [1, 2, 3]) remember({ at });
  room = JSON.stringify([{ at: 2 }, { at: 3 }]).length + 5;
  keep('goose-steps', 'steps');
  assert.equal(localStorage.getItem('goose-steps'), 'steps');
  assert.deepEqual(book.read(), [{ at: 2 }, { at: 3 }]);
});
