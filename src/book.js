// The history of the panel on a web page. On the desktop the program keeps it in a file.
import { local } from './storage.js';

const KEY = 'goose-history';
const REMEMBERED = 200;

export const book = {
  read: () => JSON.parse(local.getItem(KEY)) ?? [],
  clear: () => local.removeItem(KEY),
};

/** Writes something else to the storage, for which the oldest of the history make room as well. */
export function keep(key, value) {
  try {
    local.setItem(key, value);
  } catch (full) {
    const history = book.read();
    if (!history.length) throw full;
    local.setItem(KEY, JSON.stringify(history.slice(1)));
    keep(key, value);
  }
}

export function remember(exchange) {
  const history = [...book.read(), exchange].slice(-REMEMBERED);
  // A page may store a few megabytes and no more, so the oldest make room.
  while (history.length) {
    try {
      return local.setItem(KEY, JSON.stringify(history));
    } catch {
      history.shift();
    }
  }
}
