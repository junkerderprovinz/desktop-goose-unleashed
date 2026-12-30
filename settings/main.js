import '@glimstone/core/tokens.css';
import '@glimstone/core/flags.css';
import '@fontsource-variable/ibm-plex-sans';
import './settings.css';
import './glyphs.js';
import { createApp, h, ref } from 'vue';
import { applyAccent, applyOled, applyShape, applyStoredLabelModes, applyTone, applyToneStrength } from '@glimstone/core';
import { direction, language, onChange, settings, showTheme, spoken } from '../src/store.js';
import Settings from './Settings.vue';
import { learn } from './text.js';

export { troubles } from './troubles.js';

function showLook() {
  showTheme();
  applyOled(settings.oled);
  applyShape(settings.shape);
  applyAccent(settings.accent);
  applyTone(settings.tone || undefined);
  applyToneStrength(settings.toneStrength);
}

export function mount(el) {
  applyStoredLabelModes();
  // The words are no refs, so another language draws everything anew.
  const drawn = ref('');
  const app = createApp(() => drawn.value && h(Settings, { key: drawn.value }));
  // Laid over the goose's page the settings must not turn the stage around as well.
  const frame = el.parentElement === document.body ? document.documentElement : el;
  const render = async () => {
    showLook();
    const wanted = language();
    await learn();
    // Another one was picked in the meantime, and its words are still on the way.
    if (wanted !== language()) return;
    document.documentElement.lang = spoken();
    frame.dir = direction();
    drawn.value = wanted;
  };
  const stop = onChange(render);
  app.mount(el);
  render();
  return () => {
    stop();
    app.unmount();
  };
}
