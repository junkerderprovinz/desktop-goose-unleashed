import assert from 'node:assert/strict';
import { test } from 'node:test';
import { book, remember } from '../src/book.js';

const kept = new Map();
let room = Infinity;
globalThis.localStorage = {
  getItem: (key) => kept.get(key) ?? null,
  removeItem: (key) => kept.delete(key),
  setItem(key, value) {
    if (value.length > room) throw new Error('full');
    kept.set(key, value);
  },
};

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
