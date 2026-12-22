import { setGlyphResolver } from '@glimstone/react/glyphs';
import glyphs from './glyphs.json';

export function Glyph({ name }) {
  const { viewBox, svg } = glyphs[name];
  return <svg width="16" height="16" viewBox={viewBox} fill="currentColor" aria-hidden="true" dangerouslySetInnerHTML={{ __html: svg }} />;
}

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

setGlyphResolver((key) => {
  const name = THEIRS[key] ?? key;
  return glyphs[name] && <Glyph name={name} />;
});
