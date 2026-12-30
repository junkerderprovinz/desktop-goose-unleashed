// What the settings ask of the brain: in the program itself on the desktop, behind /agent on a server.
import { outcome, Problem, wish } from './socket.js';
import { settings } from './store.js';

export { Locked } from './socket.js';

const invoke = async (what) => outcome(await window.__TAURI__.core.invoke('wish', what));

// The page of the demo has no brain, and nowhere to keep a password either.
async function nobody(what) {
  if (what.wish !== 'keep') throw new Problem('noServer');
}

const ask = window.__TAURI__ ? invoke : 'agent' in document.body.dataset ? wish : nobody;

export const agent = {
  greet: (brain) => ask({ wish: 'greet', brain, folder: settings.folder }),
  knock: (tool) => ask({ wish: 'knock', tool, folder: settings.folder }),
  agenda: (calendars, from, to) => ask({ wish: 'agenda', calendars, from, to }),
  news: (feeds) => ask({ wish: 'news', feeds }),
  models: (brain) => ask({ wish: 'models', brain }),
  painters: (painter) => ask({ wish: 'painters', painter }),
  search: (query) => ask({ wish: 'search', query }),
  keep: (id, value) => ask({ wish: 'keep', id, value }),
};
