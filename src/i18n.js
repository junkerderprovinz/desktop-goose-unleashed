import { onChange } from './store.js';
import { vocabulary } from './words.js';
import en from './words/en.js';

const { words, learn } = vocabulary(en, (lang) => import(`./words/${lang}.js`));
onChange(learn);
await learn();

export function t(path, vars = {}) {
  const value = path.split('.').reduce((o, k) => o?.[k], words());
  if (typeof value !== 'string') return value;
  return value.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? '');
}

// The letters of a word one by one. Scripts that join theirs fall apart that way, so such a word stays in one piece.
const JOINED = /[\p{Script=Arabic}\p{Script=Devanagari}]/u;
export const letters = (word) => (JOINED.test(word) ? [word] : [...new Intl.Segmenter().segment(word)].map((s) => s.segment));
