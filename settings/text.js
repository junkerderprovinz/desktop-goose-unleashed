import { vocabulary } from '../src/words.js';
import en from './words/en.js';

export const { words: t, learn } = vocabulary(en, (lang) => import(`./words/${lang}.js`));
