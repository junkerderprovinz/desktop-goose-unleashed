/**
 * Draws the README banner in both themes and the logo-only one for the support
 * thread, each as SVG and PNG, from logo-light.svg and logo-dark.svg.
 *
 * Bree Serif and Bree Light are licensed, so they are read from HOUSE_FONTS
 * (default %LOCALAPPDATA%\halleluja-fonts) and only their outlines are committed.
 * Needs @resvg/resvg-js and opentype.js, installed globally.
 */
import { execSync } from 'node:child_process';
import { readFileSync, writeFileSync } from 'node:fs';
import { createRequire } from 'node:module';
import { join } from 'node:path';

const require = createRequire(import.meta.url);
const shared = execSync('npm root -g').toString().trim();
const { Resvg } = require(`${shared}/@resvg/resvg-js`);
const opentype = require(`${shared}/opentype.js`);
const fonts = process.env.HOUSE_FONTS ?? join(process.env.LOCALAPPDATA, 'halleluja-fonts');
const font = (file) => opentype.parse(new Uint8Array(readFileSync(join(fonts, file))).buffer);
const here = (file) => new URL(file, import.meta.url);

const NAME = 'Desktop Goose Unleashed';
const CLAIM = 'Honks a lot. Helps a lot, too.';
const [W, H] = [1600, 500];
const [LEFT, RIGHT, INK, GAP, LINE_GAP] = [165, 120, 400, 70, 16];

const logo = (file) => {
  const svg = readFileSync(here(file), 'utf8');
  const [x, y, w, h] = svg.match(/viewBox="([^"]+)"/)[1].split(' ').map(Number);
  const ink = new Resvg(svg).innerBBox();
  const scale = INK / Math.max(ink.width, ink.height);
  return {
    width: ink.width * scale,
    // Placed by what is drawn, not by the box around it.
    at: (left) =>
      svg.replace(/<svg\b[^>]*>/, `<svg xmlns="http://www.w3.org/2000/svg" viewBox="${[x, y, w, h].join(' ')}" x="${(left - (ink.x - x) * scale).toFixed(2)}" y="${(H / 2 - (ink.y - y + ink.height / 2) * scale).toFixed(2)}" width="${(w * scale).toFixed(2)}" height="${(h * scale).toFixed(2)}">`),
  };
};

// opentype.js drops points of some glyphs far along a line, so each is drawn at 0 and moved.
function line(face, text, size, x, y, fill) {
  const scale = size / face.unitsPerEm;
  const glyphs = face.stringToGlyphs(text);
  return glyphs
    .map((glyph, i) => {
      const path = `<path transform="translate(${x.toFixed(2)} ${y.toFixed(2)})" d="${glyph.getPath(0, 0, size).toPathData(2)}" fill="${fill}"/>`;
      x += (glyph.advanceWidth + (glyphs[i + 1] ? face.getKerningValue(glyph, glyphs[i + 1]) : 0)) * scale;
      return path;
    })
    .join('');
}

const nameFace = font('bree-serif-regular.ttf');
const claimFace = font('bree-light.ttf');
const claimSize = 44;

function save(name, body, ground) {
  const svg = `<svg xmlns="http://www.w3.org/2000/svg" width="${W}" height="${H}" viewBox="0 0 ${W} ${H}"><rect width="${W}" height="${H}" fill="${ground}"/>${body}</svg>\n`;
  const file = `desktop-goose-unleashed-${name}`;
  writeFileSync(here(`${file}.svg`), svg);
  writeFileSync(here(`${file}.png`), new Resvg(svg).render().asPng());
}

for (const [name, file, ground, ink, grey] of [
  ['banner', 'logo-light.svg', '#ffffff', '#1f2328', '#5a5d5e'],
  ['banner-dark', 'logo-dark.svg', '#0d1117', '#e6edf3', '#9aa4ad'],
]) {
  const mark = logo(file);
  const left = LEFT + mark.width + GAP;
  const nameSize = Math.min(132, (W - RIGHT - left) / nameFace.getAdvanceWidth(NAME, 1));
  const capital = (nameFace.charToGlyph('D').getMetrics().yMax * nameSize) / nameFace.unitsPerEm;
  const claimCapital = (claimFace.charToGlyph('H').getMetrics().yMax * claimSize) / claimFace.unitsPerEm;
  const below = (-nameFace.charToGlyph('p').getMetrics().yMin * nameSize) / nameFace.unitsPerEm;
  const height = capital + below + LINE_GAP + claimCapital;
  const base = H / 2 - height / 2 + capital;
  save(name, mark.at(LEFT) + line(nameFace, NAME, nameSize, left, base, ink) + line(claimFace, CLAIM, claimSize, left, base + below + LINE_GAP + claimCapital, grey), ground);
  console.log(`${name}: name at ${nameSize.toFixed(1)}px`);
}

const mark = logo('logo-light.svg');
save('banner-logo', mark.at((W - mark.width) / 2), '#ffffff');
