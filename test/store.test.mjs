import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Window } from 'happy-dom';

const page = new Window({ url: 'http://localhost/' });
Object.assign(globalThis, { document: page.document, localStorage: page.localStorage });
globalThis.BroadcastChannel = class {
  postMessage() {}
};

let round = 0;
/** The settings as a page finds them that opens after `saved` was written. */
async function open(saved) {
  localStorage.setItem('goose-settings', JSON.stringify(saved));
  return import(`../src/store.js?${round++}`);
}

test('a prank that came with an update is off in quiet mode and back with the noise', async () => {
  const store = await open({ mode: 'quiet', pranks: { ball: false, egg: false }, loud: { ball: true, egg: false } });
  assert.equal(store.settings.pranks.safe, false);
  store.setMode('normal');
  assert.deepEqual([store.settings.pranks.safe, store.settings.pranks.ball, store.settings.pranks.egg], [true, true, false]);
});

test('a prank that an update has switched on in quiet mode is switched off again', async () => {
  const { settings } = await open({ mode: 'quiet', pranks: { ball: false, safe: true }, loud: { ball: true } });
  assert.equal(settings.pranks.safe, false);
});

test('a prank somebody wants in quiet mode stays on', async () => {
  let store = await open({ mode: 'normal' });
  store.setMode('quiet');
  store.change({ pranks: { ...store.settings.pranks, safe: true } });
  store = await open(JSON.parse(localStorage.getItem('goose-settings')));
  assert.deepEqual([store.settings.pranks.safe, store.settings.pranks.bin], [true, false]);
});

test('outside quiet mode a new prank is on', async () => {
  const { settings } = await open({ mode: 'normal', pranks: { ball: false } });
  assert.deepEqual([settings.pranks.safe, settings.pranks.ball], [true, false]);
});
