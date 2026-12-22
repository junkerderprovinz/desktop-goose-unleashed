import '@glimstone/core/tokens.css';
import '@glimstone/core/flags.css';
import '@fontsource-variable/ibm-plex-sans';
import './settings.css';
import { createRoot } from 'react-dom/client';
import { applyAccent, applyOled, applyShape, applyStoredLabelModes, applyTone, applyToneStrength } from '@glimstone/core';
import { language, onChange, settings, showTheme, spoken } from '../src/store.js';
import { Settings } from './Settings.jsx';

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
  const root = createRoot(el);
  const render = () => {
    showLook();
    document.documentElement.lang = spoken();
    root.render(<Settings key={language()} />);
  };
  const stop = onChange(render);
  render();
  return () => {
    stop();
    root.unmount();
  };
}
