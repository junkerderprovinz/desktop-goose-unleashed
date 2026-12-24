import assert from 'node:assert/strict';
import { test } from 'node:test';
import { Window } from 'happy-dom';

const page = new Window({ url: 'http://tauri.localhost/window.html' });
Object.assign(globalThis, { window: page, document: page.document, location: page.location, localStorage: page.localStorage });
globalThis.addEventListener = page.addEventListener.bind(page);
globalThis.getSelection = page.getSelection.bind(page);
// A real one would keep the test running.
globalThis.BroadcastChannel = class {};
page.__TAURI__ = { core: {}, event: { listen() {} } };
const { honks } = await import('../src/link.js');

function rightClick(el) {
  const e = new page.MouseEvent('contextmenu', { bubbles: true, cancelable: true });
  el.dispatchEvent(e);
  return e.defaultPrevented;
}

test('a right click opens the menu of the browser only over text one can copy or paste', () => {
  page.document.body.innerHTML = '<p>All done</p><textarea></textarea><input>';
  const [text, area, field] = page.document.body.children;
  assert.equal(rightClick(text), true);
  assert.equal(rightClick(area), false);
  assert.equal(rightClick(field), false);
  page.getSelection().selectAllChildren(text);
  assert.equal(rightClick(text), false);
});

test('her own honks arrive although the web view never gets around to reading them', async (t) => {
  t.mock.timers.enable({ apis: ['setTimeout'] });
  globalThis.OfflineAudioContext = class {
    decodeAudioData = () => new Promise(() => {});
  };
  localStorage.setItem('goose-honks', JSON.stringify(['data:audio/mpeg;base64,bXAz', 'data:audio/ogg;base64,b2dn']));
  const sent = honks();
  t.mock.timers.tick(5000);
  assert.deepEqual(await sent, ['bXAz', 'b2dn']);
});
