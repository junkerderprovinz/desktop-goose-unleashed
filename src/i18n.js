import { onChange, spoken } from './store.js';

let language;
let words;
const listeners = new Set();

async function learn() {
  const wanted = spoken();
  if (wanted === language) return;
  const found = await (await fetch(new URL(`words/${wanted}.json`, import.meta.url))).json();
  if (wanted !== spoken()) return;
  [language, words] = [wanted, found];
  listeners.forEach((fn) => fn());
}
onChange(learn);
await learn();

/** Calls `fn` once the words of another language are there, which is a while after the settings changed. */
export function onWords(fn) {
  listeners.add(fn);
  return () => listeners.delete(fn);
}

export function t(path, vars = {}) {
  const value = path.split('.').reduce((o, k) => o?.[k], words);
  if (typeof value !== 'string') return value;
  return value.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? '');
}
