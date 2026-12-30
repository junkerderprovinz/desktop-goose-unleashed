// Which of several open pages looks after the appointments, the news and the glass of water. One in sight goes before a
// hidden one.
import { keep } from './book.js';
import { local } from './storage.js';

const KEY = 'goose-duty';
const me = Math.random();
// A hidden page may get to look at the clock only once a minute.
const GONE = 150_000;

const holder = () => JSON.parse(local.getItem(KEY)) ?? { at: 0 };

export function onDuty() {
  const { id, at, hidden } = holder();
  const free = Date.now() - at > GONE || (hidden && !document.hidden);
  if (id !== me && !free) return false;
  keep(KEY, JSON.stringify({ id: me, at: Date.now(), hidden: document.hidden }));
  return true;
}

addEventListener('pagehide', () => holder().id === me && local.removeItem(KEY));
