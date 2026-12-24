import { onChange, spoken } from './store.js';

let language;
let words;

async function learn() {
  const wanted = spoken();
  if (wanted === language) return;
  const found = await (await fetch(new URL(`words/${wanted}.json`, import.meta.url))).json();
  if (wanted === spoken()) [language, words] = [wanted, found];
}
onChange(learn);
await learn();

export function t(path, vars = {}) {
  const value = path.split('.').reduce((o, k) => o?.[k], words);
  if (typeof value !== 'string') return value;
  return value.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? '');
}
