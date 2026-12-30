import { shallowRef } from 'vue';
import { onWords, t as say } from '../src/i18n.js';

// Whatever is on the screen follows once the words of another language are there.
const learned = shallowRef(0);
onWords(() => learned.value++);

export const t = (...what) => (learned.value, say(...what));
