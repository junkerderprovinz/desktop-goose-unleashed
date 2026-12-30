import assert from 'node:assert/strict';
import { readdirSync, readFileSync } from 'node:fs';
import { test } from 'node:test';

const LANGUAGES = [
  'ar', 'bg', 'ca', 'cs', 'da', 'de', 'el', 'en', 'es', 'et', 'eu', 'fa', 'fi', 'fr', 'gl', 'he', 'hi', 'hr', 'hu', 'id', 'is',
  'it', 'ja', 'ko', 'lt', 'lv', 'ms', 'nl', 'no', 'pl', 'pt', 'ro', 'ru', 'sk', 'sl', 'sr', 'sv', 'th', 'tr', 'uk', 'vi', 'zh',
];
const holes = (text) => (text.match(/\{\w+\}/g) ?? []).sort().join();

// Walks two vocabularies side by side and lists where the second does not match the first.
function compare(a, b, path, wrong) {
  if (typeof a === 'string') {
    if (typeof b !== 'string' || !b.trim()) wrong.push(`${path}: no text`);
    else if (holes(a) !== holes(b)) wrong.push(`${path}: ${holes(a) || 'nothing'} to fill in, not ${holes(b) || 'nothing'}`);
    else if (/[\u2013\u2014<>"]/.test(b)) wrong.push(`${path}: a dash, an angle bracket or a straight quote`);
    return;
  }
  if (!b || Array.isArray(a) !== Array.isArray(b)) return void wrong.push(`${path}: missing`);
  const [here, there] = [Object.keys(a), Object.keys(b)];
  // A long list is a pile of jokes, and not every language has the same ones.
  const jokes = here.length > 3 && typeof a[0] === 'string';
  if (jokes && there.length > 3) return void b.forEach((text, i) => compare('', text, `${path}.${i}`, wrong));
  if (here.length !== there.length) wrong.push(`${path}: ${there.length} entries, not ${here.length}`);
  for (const key of here) compare(a[key], b[key], path ? `${path}.${key}` : key, wrong);
}

test('the menu calls the modes what the settings call them', () => {
  for (const lang of LANGUAGES) {
    const [menu, window] = ['src', 'settings'].map((place) => JSON.parse(readFileSync(new URL(`../${place}/words/${lang}.json`, import.meta.url), 'utf8')));
    assert.equal(menu.mode, window.mode, lang);
    assert.deepEqual(menu.modes, Object.fromEntries(Object.entries(window.modes).map(([id, [title]]) => [id, title])), lang);
  }
});

for (const place of ['src', 'settings']) {
  const folder = new URL(`../${place}/words/`, import.meta.url);
  const read = (lang) => JSON.parse(readFileSync(new URL(`${lang}.json`, folder), 'utf8'));
  const en = read('en');

  test(`${place} speaks every language`, () => {
    assert.deepEqual(readdirSync(folder).sort(), LANGUAGES.map((lang) => `${lang}.json`));
  });

  for (const lang of LANGUAGES.filter((lang) => lang !== 'en')) {
    test(`${place} has every text in ${lang}`, () => {
      const wrong = [];
      const words = read(lang);
      compare(en, words, '', wrong);
      // The first word of a meme picks its picture, the last one of a question its sound or prop.
      for (const list of ['memes', 'memesBooh'].filter((list) => en[list])) {
        assert.deepEqual(words[list].map(([picture]) => picture), en[list].map(([picture]) => picture));
      }
      assert.deepEqual(words.dialogs?.map((d) => d[4]), en.dialogs?.map((d) => d[4]));
      assert.deepEqual(wrong, []);
    });
  }
}
