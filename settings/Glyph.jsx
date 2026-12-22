import { setGlyphResolver } from '@glimstone/react/glyphs';
import glyphs from './glyphs.json';

export function Glyph({ name }) {
  const { viewBox, svg } = glyphs[name];
  return <svg width="16" height="16" viewBox={viewBox} fill="currentColor" aria-hidden="true" dangerouslySetInnerHTML={{ __html: svg }} />;
}

setGlyphResolver((key) => (glyphs[key] ? <Glyph name={key} /> : undefined));
