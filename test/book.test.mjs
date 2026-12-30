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

const ats = () => book.read().map(({ at }) => at);

test('the history lets go of whole talks and keeps the ones that went on', () => {
  room = Infinity;
  book.clear();
  remember({ at: 1 });
  for (const at of [2, 3, 4]) remember({ at, talk: 2, from: null });
  for (let at = 5; at <= 200; at++) remember({ at });
  remember({ at: 201, talk: 1 });
  assert.equal(ats().length, 201);
  for (const at of [202, 203]) remember({ at, talk: 1 });
  assert.deepEqual([ats().length, ...ats().slice(0, 3)], [200, 1, 5, 6]);
});

test('a talk that fills the history alone loses its beginning', () => {
  book.clear();
  for (let at = 0; at <= 200; at++) remember({ at, talk: 7 });
  assert.deepEqual([ats().length, ats()[0]], [200, 1]);
});

test('a full storage lets go of the talk that rested longest', () => {
  book.clear();
  remember({ at: 1 });
  remember({ at: 2, talk: 2 });
  remember({ at: 3, talk: 2 });
  room = JSON.stringify(book.read()).length + 5;
  remember({ at: 4, talk: 1 });
  assert.deepEqual(ats(), [1, 4]);
});
