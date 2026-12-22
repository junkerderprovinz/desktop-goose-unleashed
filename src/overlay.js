// Puts the goose over a page: <script src="http://localhost:5173/overlay.js"></script>
{
  const home = new URL('.', document.currentScript.src);
  const frame = document.createElement('iframe');
  frame.src = new URL('?overlay', home);
  frame.title = 'Goose';
  frame.allow = 'autoplay';
  frame.style.cssText = 'position: fixed; inset: 0; width: 100%; height: 100%; border: 0; z-index: 2147483647; pointer-events: none';
  let hits = [];
  let at = { x: -1, y: -1 };

  // The frame covers everything, so it takes the pointer only over something of its own.
  function point() {
    const over = hits.some((r) => at.x >= r.x && at.x <= r.x + r.w && at.y >= r.y && at.y <= r.y + r.h);
    frame.style.pointerEvents = over ? 'auto' : 'none';
    return over;
  }

  function follow({ clientX: x, clientY: y }) {
    at = { x, y };
    return point();
  }

  const tell = (message) => frame.contentWindow.postMessage(message, home.origin);

  addEventListener('pointermove', (e) => {
    follow(e);
    tell(at);
  });
  // A finger gives no warning, so its first tap lands on the page and is passed on.
  const onTouch = (e) => {
    if (!follow(e.touches[0])) return;
    e.preventDefault();
    tell({ ...at, tap: true });
  };
  addEventListener('touchstart', onTouch, { passive: false });
  addEventListener('message', ({ source, data }) => {
    if (source !== frame.contentWindow) return;
    if (data.hits) hits = data.hits;
    else at = data;
    point();
    if (!data.hits) return;
    // A frame with another colour scheme than its page loses its transparent ground.
    frame.style.colorScheme = data.scheme;
    document.documentElement.style.cursor = data.robbed ? 'none' : '';
  });
  document.body.append(frame);
}
