import { componentText } from '@glimstone/core';
import { spoken } from '../src/store.js';
import en from './words/en.json';

let words = en;

export const t = () => words;

// English is always at hand, the others are fetched once somebody picks them.
export async function learn() {
  const lang = spoken();
  const found = lang === 'en' ? en : (await import(`./words/${lang}.json`)).default;
  if (lang === spoken()) words = found;
}

// What GlimStone's own parts say.
export const theirs = () => componentText(spoken());

export const fill = (text, vars) => text.replace(/\{(\w+)\}/g, (_, k) => vars[k] ?? '');
