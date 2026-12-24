// The panel, the menu or the picker, each alone in a window. The program says what it shows and where it goes.
import { direction, onChange, showTheme, spoken } from './store.js';
import { mountMenu, mountPanel, mountPicker } from './ui/ui.js';

const { invoke } = window.__TAURI__.core;
const kind = location.hash.slice(1);
const el = document.querySelector('section');
el.className = kind;
document.documentElement.style.setProperty('--screen', `${screen.height}px`);

function dress() {
  showTheme();
  document.documentElement.lang = spoken();
  el.dir = direction();
}
onChange(dress);
dress();

const { show } = { panel: mountPanel, menu: mountMenu, picker: mountPicker }[kind](el, (act) => invoke('act', act));
const measure = () => el.hidden || invoke('size', { width: el.offsetWidth, height: el.offsetHeight });
new ResizeObserver(measure).observe(el);

addEventListener('keydown', (e) => e.key === 'Escape' && invoke('escape'));
await window.__TAURI__.event.listen('show', async ({ payload }) => {
  await show(payload);
  measure();
});
invoke('ready');
