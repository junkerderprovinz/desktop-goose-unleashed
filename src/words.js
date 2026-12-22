import { spoken } from './store.js';

// The words of the language in use. English is always at hand, the others are fetched once somebody picks them.
export function vocabulary(en, fetch) {
  let words = en;
  return {
    words: () => words,
    async learn() {
      const lang = spoken();
      const found = lang === 'en' ? en : (await fetch(lang)).default;
      if (lang === spoken()) words = found;
    },
  };
}
