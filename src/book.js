// The history of the panel on a web page. On the desktop the program keeps it in a file.
const KEY = 'goose-history';
const REMEMBERED = 200;

export const book = {
  read: () => JSON.parse(localStorage.getItem(KEY)) ?? [],
  clear: () => localStorage.removeItem(KEY),
};

export function remember(exchange) {
  const history = [...book.read(), exchange].slice(-REMEMBERED);
  // A page may store a few megabytes and no more, so the oldest make room.
  while (history.length) {
    try {
      return localStorage.setItem(KEY, JSON.stringify(history));
    } catch {
      history.shift();
    }
  }
}
