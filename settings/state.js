import { shallowRef } from 'vue';
import { onChange, settings } from '../src/store.js';

export const state = shallowRef(settings);
onChange(() => (state.value = settings));
