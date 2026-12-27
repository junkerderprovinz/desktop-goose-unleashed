import { computed, onBeforeUnmount, onMounted, ref } from 'vue';
import { openInBrowser } from '@glimstone/core';

export const REPO = 'https://github.com/junkerderprovinz/desktop-goose-unleashed';
const LATEST = 'https://api.github.com/repos/junkerderprovinz/desktop-goose-unleashed/releases/latest';

// Both come from package.json and installer/go.mod, through vite.config.js.
export const VERSION = __VERSION__;
export const INSTALLER = __INSTALLER__;

const tauri = window.__TAURI__;
export const desktop = Boolean(tauri);
const invoke = (...args) => tauri.core.invoke(...args);

export const openUrl = desktop ? (url) => invoke('open_url', { url }) : openInBrowser;

const newer = (a, b) => a.localeCompare(b, 'en', { numeric: true }) > 0;

// A page in the browser can only look, the server behind it is updated like any other container.
async function look(tell) {
  tell({ kind: 'checking' });
  try {
    const res = await fetch(LATEST);
    if (!res.ok && res.status !== 404) throw new Error(`GitHub: ${res.status}`);
    const found = res.ok ? (await res.json()).tag_name.replace(/^v/, '') : VERSION;
    tell(newer(found, VERSION) ? { kind: 'available', version: found } : { kind: 'current', checkedAt: Date.now() });
  } catch (e) {
    tell({ kind: 'failed', reason: e.message });
  }
}

// What this computer lets her do comes with it.
const about = ref({ able: false, auto: false, stand: { kind: 'unchecked' }, can: { windows: true, fullScreen: true, screen: true }, wayland: false });

export function useUpdates() {
  const tell = (stand) => (about.value.stand = stand);
  if (desktop) {
    let deaf;
    onMounted(() => {
      deaf = tauri.event.listen('update', ({ payload }) => tell(payload));
      invoke('update_stand').then((found) => (about.value = found));
    });
    onBeforeUnmount(() => deaf.then((stop) => stop()));
  }
  return {
    about,
    state: computed(() => {
      const { stand } = about.value;
      return stand.checkedAt ? { ...stand, checkedAt: new Date(stand.checkedAt) } : stand;
    }),
    check: () => (desktop ? invoke('update_check') : look(tell)),
    install: () => invoke('update_install'),
    restart: () => invoke('update_restart'),
    setAuto: (on) => invoke('update_auto', { on }).then(() => (about.value.auto = on)),
  };
}
