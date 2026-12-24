import { h } from 'vue';
import { setGlyphResolver } from '@glimstone/vue';
import drawings from './glyphs.json';

const draw = ({ viewBox, svg }) => () => h('svg', { width: 16, height: 16, viewBox, fill: 'currentColor', 'aria-hidden': 'true', innerHTML: svg });

export const GLYPHS = Object.fromEntries(Object.entries(drawings).map(([name, drawing]) => [name, draw(drawing)]));

// What the components call the buttons they bring along.
const THEIRS = {
  'common.close': 'Close',
  'common.copy': 'Copy',
  'version.check': 'Sync',
  'version.guide': 'Manual',
  'version.restart': 'Refresh',
  'version.update': 'Download',
  'version.whatsNew': 'WhatsNew',
};

setGlyphResolver((key) => GLYPHS[THEIRS[key] ?? key]);
