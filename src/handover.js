// Hands over what the pages of 1.0 kept in the web view.
import { honks, memes } from './link.js';

const memory = {};
for (const key of Object.keys(localStorage)) {
  if (key.startsWith('goose-') && key !== 'goose-settings' && key !== 'goose-honks') memory[key] = localStorage.getItem(key);
}
const settings = JSON.parse(localStorage.getItem('goose-settings')) ?? {};
window.__TAURI__.core.invoke('handover', { settings, memory, honks: await honks(), memes: await memes() });
