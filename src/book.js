// The history of the panel on a web page. On the desktop the program keeps it in a file.
import { local } from './storage.js';
import { talks } from './talks.js';

const KEY = 'goose-history';
/** It goes back at least this many exchanges, and further where they would tear a talk apart. */
const REMEMBERED = 200;

export const book = {
  read: () => JSON.parse(local.getItem(KEY)) ?? [],
  clear: () => local.removeItem(KEY),
};

/** The history without the talk that rested longest. The only one there is loses its beginning. */
function shorter(history) {
  const oldest = talks(history).at(-1);
  const rest = history.filter((exchange) => !oldest.includes(exchange));
  return rest.length ? rest : history.slice(1);
}

/** Writes something else to the storage, for which the oldest talks make room as well. */
export function keep(key, value) {
  try {
    local.setItem(key, value);
  } catch (full) {
    const history = book.read();
    if (!history.length) throw full;
    local.setItem(KEY, JSON.stringify(shorter(history)));
    keep(key, value);
  }
}

export function remember(exchange) {
  let history = [...book.read(), exchange];
  while (history.length > REMEMBERED) {
    const rest = shorter(history);
    if (rest.length < REMEMBERED) break;
    history = rest;
  }
  // A page may store a few megabytes and no more, so the oldest talks make room.
  while (history.length) {
    try {
      return local.setItem(KEY, JSON.stringify(history));
    } catch {
      history = shorter(history);
    }
  }
}
