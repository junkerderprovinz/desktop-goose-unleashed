// The panel, the menu or the picker, each alone in a window. The program says what it shows and where it goes.
import { change, direction, onChange, showTheme, spoken } from './store.js';
import { mountMenu, mountPanel, mountPicker } from './ui/ui.js';

const { invoke } = window.__TAURI__.core;
const kind = location.hash.slice(1);
const el = document.querySelector('section');
el.className = kind;
// The window follows the size of the page and not the other way round.
document.documentElement.style.setProperty('--room-x', `${screen.width}px`);
document.documentElement.style.setProperty('--room-y', `${screen.height}px`);

function dress() {
  showTheme();
  document.documentElement.lang = spoken();
  el.dir = direction();
}
onChange(dress);
dress();

function pass(act) {
  if (act.act !== 'resize') return invoke('act', act);
  change({ bubble: act.size });
  invoke('changed', { settings: { bubble: act.size } });
}

// The program keeps the history in a file.
const book = { read: () => invoke('history'), clear: () => invoke('forget') };
const panel = (el, pass) => mountPanel(el, pass, { book });

const { show } = { panel, menu: mountMenu, picker: mountPicker }[kind](el, pass);
const measure = () => el.hidden || invoke('size', { width: el.offsetWidth, height: el.offsetHeight });
new ResizeObserver(measure).observe(el);

// A window that lets clicks through would lose a corner somebody is pulling at.
for (const type of ['pointerdown', 'pointerup', 'pointercancel']) addEventListener(type, () => invoke('hold', { on: type === 'pointerdown' }));
addEventListener('keydown', (e) => e.key === 'Escape' && invoke('escape'));
await window.__TAURI__.event.listen('show', async ({ payload }) => {
  await show(payload);
  measure();
});
invoke('ready');
