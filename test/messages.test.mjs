import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Window } from 'happy-dom';

const page = new Window({ url: 'http://tauri.localhost/settings/index.html' });
Object.assign(globalThis, { window: page, document: page.document, location: page.location, localStorage: page.localStorage });
globalThis.addEventListener = page.addEventListener.bind(page);
globalThis.getSelection = page.getSelection.bind(page);

let link;
const heard = [];
globalThis.BroadcastChannel = class {
  constructor() {
    link = this;
  }
  postMessage(data) {
    heard.push(data);
  }
};

const asked = [];
const answers = {};
page.__TAURI__ = {
  core: {
    invoke: async (name, args) => {
      asked.push(name);
      if (answers[name] instanceof Error) throw answers[name].message;
      return answers[name]?.(args) ?? null;
    },
  },
  event: { listen() {} },
};
// The piles of pictures, which the page keeps in a database.
globalThis.indexedDB = {
  open() {
    const request = {};
    queueMicrotask(() => {
      const store = { objectStore: () => ({ getAll: () => ({ result: [] }) }) };
      request.result = { transaction: () => (queueMicrotask(() => store.oncomplete()), store), close() {} };
      request.onsuccess();
    });
    return request;
  },
};

localStorage.setItem('goose-settings', '{}');
localStorage.setItem('goose-memes-due', '1');
const arrives = async (list, count) => {
  for (let tries = 0; list.length < count && tries < 200; tries++) await new Promise((done) => setTimeout(done, 10));
};
await import('../src/link.js?settings');

test('pictures the program never got are sent once more when the settings open', async () => {
  await arrives(asked, 1);
  assert.deepEqual(asked.splice(0), ['memes']);
  assert.equal(localStorage.getItem('goose-memes-due'), null);
});

test('pictures added while others are on their way stay due', async () => {
  localStorage.setItem('goose-memes-due', '2');
  answers.memes = () => localStorage.setItem('goose-memes-due', '3');
  link.onmessage({ data: 'memes' });
  await arrives(asked, 1);
  assert.equal(localStorage.getItem('goose-memes-due'), '3');
  asked.length = 0;
});

test('a sound that has to be converted first arrives before the wish to hear it', async () => {
  globalThis.OfflineAudioContext = class {
    decodeAudioData = () => new Promise((_, reject) => setTimeout(reject, 5));
  };
  localStorage.setItem('goose-honks', JSON.stringify(['data:audio/ogg;base64,b2dn']));
  link.onmessage({ data: 'honks' });
  link.onmessage({ data: 'honk' });
  await arrives(asked, 2);
  assert.deepEqual(asked.splice(0), ['honks', 'poke']);
});

test('the page hears which honks nobody can play', async () => {
  answers.honks = () => [1];
  heard.length = 0;
  link.onmessage({ data: 'honks' });
  await arrives(heard, 1);
  assert.deepEqual(heard, [{ unheard: [1] }]);
});

test('the page hears that the settings could not be saved, and that they can be again', async () => {
  heard.length = 0;
  answers.changed = new Error('The disk is full');
  link.onmessage({ data: 'changed' });
  await arrives(heard, 1);
  assert.deepEqual(heard, [{ unsaved: 'The disk is full' }]);
  answers.changed = null;
  link.onmessage({ data: 'changed' });
  link.onmessage({ data: 'changed' });
  await arrives(heard, 2);
  assert.deepEqual(heard, [{ unsaved: 'The disk is full' }, { unsaved: '' }]);
});
