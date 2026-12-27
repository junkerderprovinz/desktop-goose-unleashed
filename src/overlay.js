// Puts the goose over a page: <script src="http://localhost:5173/overlay.js"></script>
{
  const home = new URL('.', document.currentScript.src);
  const cover = 'position: fixed; inset: 0; width: 100%; height: 100%; border: 0; z-index: 2147483647;';
  const frame = document.createElement('iframe');
  frame.src = new URL('?overlay', home);
  frame.title = 'Goose';
  frame.allow = 'autoplay';
  frame.style.cssText = `${cover} pointer-events: none`;
  // Cut down to her boxes, and below the frame. The page hears nothing of a pointer over one of its own
  // frames, but this catches it there as soon as it reaches her.
  const gate = document.createElement('div');
  gate.style.cssText = `${cover} touch-action: none; clip-path: inset(50%)`;
  const noCursor = new CSSStyleSheet();
  noCursor.replaceSync('* { cursor: none !important }');
  let hits = [];
  let at = {};
  let over = null;
  let cursor = '';

  // The frame covers everything, so it takes the pointer only over something of its own.
  function point() {
    const hers = hits.some((r) => at.x >= r.x && at.x <= r.x + r.w && at.y >= r.y && at.y <= r.y + r.h);
    frame.style.pointerEvents = hers ? 'auto' : 'none';
  }

  function pass(e) {
    at = { x: e.clientX, y: e.clientY };
    point();
    const hers = e.target === gate;
    if (e.target !== over) {
      over = e.target;
      ({ cursor } = getComputedStyle(over));
    }
    if (hers && e.type === 'contextmenu') e.preventDefault();
    if (e.type === 'pointerdown' && e.button !== 0) return;
    // The frame opens up right below, and without this it would get the rest of the press.
    if (hers && e.type === 'pointerdown') gate.setPointerCapture(e.pointerId);
    frame.contentWindow.postMessage({ type: e.type, ...at, cursor, hers, touch: e.pointerType === 'touch' }, home.origin);
    if (e.pointerType !== 'touch' || !['pointerup', 'pointercancel'].includes(e.type)) return;
    // A finger is nowhere between two taps, and the next one may be for the page.
    at = {};
    point();
  }

  for (const type of ['pointermove', 'pointerdown', 'pointerup', 'pointercancel', 'contextmenu', 'dragover']) addEventListener(type, pass, true);
  addEventListener('message', ({ source, data }) => {
    if (source !== frame.contentWindow) return;
    if (data.hits) hits = data.hits;
    if (data.at) ({ at } = data);
    point();
    if (!data.hits) return;
    gate.style.clipPath = `path("M0 0${hits.map(({ x, y, w, h }) => `M${x} ${y}h${w}v${h}h${-w}Z`).join('')}")`;
    // A frame with another colour scheme than its page loses its transparent ground.
    frame.style.colorScheme = data.scheme;
    const others = document.adoptedStyleSheets.filter((sheet) => sheet !== noCursor);
    document.adoptedStyleSheets = data.robbed ? [...others, noCursor] : others;
  });
  document.body.append(gate, frame);
}
