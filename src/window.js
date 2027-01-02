// The panel, the menu or the picker, each alone in a window. The program says what it shows and where it goes.
import { change, direction, onChange, showTheme, spoken } from './store.js';
import { mountMenu, mountPanel, mountPicker, picksWord } from './ui/ui.js';

const { invoke } = window.__TAURI__.core;
const kind = location.hash.slice(1);
const el = document.querySelector('section');
el.className = kind;
// WebKit leaves the zoom of the page out of everything it says about the screen and the window. On a Mac, where nothing
// is zoomed, it takes the window for 0 wide.
const zoom = () => (outerWidth || innerWidth) / innerWidth;

// The window follows the size of the page and not the other way round.
function takeRoom() {
  document.documentElement.style.setProperty('--room-x', `${screen.width / zoom()}px`);
  document.documentElement.style.setProperty('--room-y', `${screen.height / zoom()}px`);
}
addEventListener('resize', takeRoom);
takeRoom();

function dress() {
  showTheme();
  document.documentElement.lang = spoken();
  el.dir = direction();
}
onChange(dress);
dress();

function pass(act) {
  if (act.act !== 'keep') return invoke('act', act);
  change(act.settings);
  invoke('changed', { settings: act.settings });
}

// The program keeps the history in a file.
const book = { read: () => invoke('history'), clear: () => invoke('forget') };
const panel = (el, pass) => mountPanel(el, pass, { book, zoom });

const mount = kind === 'panel' ? panel : kind === 'menu' ? mountMenu : mountPicker;
const { show } = mount(el, pass);
const measure = () => el.hidden || invoke('size', { width: el.offsetWidth, height: el.offsetHeight });
new ResizeObserver(measure).observe(el);

// A window that lets clicks through would lose a corner somebody is pulling at.
for (const type of ['pointerdown', 'pointerup', 'pointercancel']) addEventListener(type, () => invoke('hold', { on: type === 'pointerdown' }));
addEventListener('keydown', (e) => e.key === 'Escape' && !picksWord(e) && invoke('escape'));
await window.__TAURI__.event.listen('show', async ({ payload }) => {
  await show(payload);
  measure();
});
invoke('ready');
