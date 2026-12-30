// Where the pages keep things and how they hear of each other. A browser can refuse both to a frame on somebody else's
// page. What is kept then lasts as long as the page, and only the settings inside the page are heard.
function storage(name) {
  try {
    const own = globalThis[name];
    own.getItem('');
    return own;
  } catch {
    const kept = new Map();
    return { getItem: (key) => kept.get(key) ?? null, setItem: (key, value) => kept.set(key, value), removeItem: (key) => kept.delete(key) };
  }
}

export const local = storage('localStorage');
export const session = storage('sessionStorage');

const near = new Set();
class Near {
  constructor() {
    near.add(this);
  }
  postMessage(data) {
    for (const other of near) if (other !== this) queueMicrotask(() => other.onmessage({ data }));
  }
}

export function channel() {
  try {
    return new BroadcastChannel('goose');
  } catch {
    return new Near();
  }
}
