// Drawings of the things a goose drags around or leaves behind.
const splash = () => {
  const [x, y, r] = [Math.random() * 36, Math.random() * 36, 0.7 + Math.random() * 1.4];
  return `<circle cx="${x.toFixed(1)}" cy="${y.toFixed(1)}" r="${r.toFixed(1)}"/>`;
};
const SHINE = '<path d="M9.5 16.5q3 .4 4.6-1.5M21.5 15q1.8 2 4.7 1.5" fill="none" stroke="#b5926a" stroke-width="1.2" stroke-linecap="round" opacity=".75"/>';

// A webbed foot, toes up. The web thins out as the mud wears off.
export const footprint = (wet) =>
  '<svg viewBox="0 0 36 36">' +
  `<path opacity="${Math.min(1, 0.35 + wet).toFixed(2)}" d="M18 34c-2.4 0-3.7-2-4.2-4.6L2.6 14.8c-1.8-2.6 1-5.2 3.6-3.6Q12.5 14.3 16 5.2c.7-2.7 3.3-2.7 4 0q3.5 9.1 9.8 6c2.6-1.6 5.4 1 3.6 3.6L22.2 29.4C21.7 32 20.4 34 18 34Z"/>` +
  '<path d="M18 31 5 13.2M18 31V5.5M18 31l13-17.8" fill="none" stroke="#2f1d0e" stroke-width="2.8" stroke-linecap="round"/>' +
  '<ellipse cx="18" cy="31" rx="2.8" ry="2.4" fill="#2f1d0e"/>' +
  (wet > 0.45 ? SHINE + Array.from({ length: 4 }, splash).join('') : '') +
  '</svg>';

export const EGG =
  '<svg viewBox="0 0 44 56"><ellipse cx="22" cy="52" rx="15" ry="3.5" fill="#000" opacity=".16"/><path d="M22 3c9 0 17 15 17 28 0 12-7.5 20-17 20S5 43 5 31C5 18 13 3 22 3Z" fill="#fbf3e2"/><path d="M30 8c5 6 9 15 9 23 0 12-7.5 20-17 20-6 0-11-3-14-8 14 5 27-10 22-35Z" fill="#e8dabf"/><ellipse cx="16" cy="19" rx="4" ry="7" fill="#fff" transform="rotate(18 16 19)"/></svg>';

export const STICK =
  '<svg viewBox="0 0 120 34"><path d="M4 22 70 14l18-11 5 5-14 10 36-2c4 0 4 7 0 7L58 25 6 30c-5 0-6-7-2-8Z" fill="#8a5a33"/><path d="M6 27 58 21l57-1c2 0 2 3 0 3L58 25 6 30Z" fill="#6b4426"/><path d="m22 23 14-2M66 18l10-1M92 19l9 0" stroke="#b98253" stroke-width="2" stroke-linecap="round"/></svg>';

export const ARROW =
  '<svg viewBox="0 0 20 28"><path d="M2 2v20l5-4.5 3.5 8 3.5-1.5-3.5-8H17Z" fill="#fff" stroke="#1b1a17" stroke-width="1.6" stroke-linejoin="round"/></svg>';

export const HAND =
  '<svg viewBox="0 0 24 28"><path d="M8.5 13V3.6c0-2.1 3-2.1 3 0V11c0-1.9 3-1.9 3 0v1c0-1.9 3-1.9 3 0v1.2c0-1.8 2.8-1.8 2.8 0v6.3c0 4-2.6 6.5-6.3 6.5h-1.6c-2.6 0-4.4-1.2-5.8-3.3l-3.3-5c-1.1-1.8 1.2-3.5 2.6-2Z" fill="#fff" stroke="#1b1a17" stroke-width="1.5" stroke-linejoin="round"/><path d="M11.5 11v4.5M14.5 12v3.5M17.5 13.2v2.3" stroke="#1b1a17" stroke-width="1.2" stroke-linecap="round"/></svg>';

export const IBEAM =
  '<svg viewBox="0 0 12 28"><path d="M2 2.5h3l1 1 1-1h3M2 25.5h3l1-1 1 1h3M6 3.5v21" fill="none" stroke="#fff" stroke-width="3.4" stroke-linecap="round"/><path d="M2 2.5h3l1 1 1-1h3M2 25.5h3l1-1 1 1h3M6 3.5v21" fill="none" stroke="#1b1a17" stroke-width="1.5" stroke-linecap="round"/></svg>';

export const SHADES =
  '<svg viewBox="0 0 44 12" shape-rendering="crispEdges"><path d="M0 0h44v3h-2v3h-2v3h-2v2H28V9h-2V6h-2V3h-4v3h-2v3h-2v2H6V9H4V6H2V3H0Z" fill="#14130f"/><path d="M6 3h3v2H6Zm3 2h3v2H9Zm19-2h3v2h-3Zm3 2h3v2h-3Z" fill="#fff"/></svg>';

export const CHART =
  '<svg viewBox="0 0 220 150"><path d="M0 30h220M0 60h220M0 90h220M0 120h220M44 0v150M88 0v150M132 0v150M176 0v150" stroke="#fff" opacity=".18"/><path d="m8 132 40-22 26 14 44-46 24 12 46-58" fill="none" stroke="#fcc419" stroke-width="9" stroke-linejoin="round"/><path d="m170 20 34-8-4 35Z" fill="#fcc419"/></svg>';
