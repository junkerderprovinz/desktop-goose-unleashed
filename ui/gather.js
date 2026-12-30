import { onMounted, onUnmounted, ref, shallowRef } from 'vue';
import { redraw } from '../src/redraw.js';

// How many go along at once, and how many of them as pictures.
const MOST = 8;
const PICTURES = 4;
const LARGEST = 20 * 2 ** 20;
// In base64, which is a third longer. The server takes 100 MB in one piece, and the pictures need some of it.
const TOGETHER = (50 * 2 ** 20 * 4) / 3;
// No brain looks any closer than this.
const LONGEST = 2000;
const SMALL = 240;
// Past this size a picture goes as JPEG.
const HEAVY = 3e6;

const within = (longest) => (width, height) => longest / Math.max(width, height);

function jpeg(canvas) {
  const context = canvas.getContext('2d');
  // JPEG would turn everything transparent black.
  context.globalCompositeOperation = 'destination-over';
  context.fillStyle = '#fff';
  context.fillRect(0, 0, canvas.width, canvas.height);
  return canvas.toDataURL('image/jpeg', 0.88);
}

const base64 = (file) =>
  new Promise((resolve, reject) => {
    const reader = new FileReader();
    // Nothing at all has no comma in some browsers.
    reader.onload = () => resolve(reader.result.split(',')[1] ?? '');
    reader.onerror = () => reject(reader.error);
    reader.readAsDataURL(file);
  });

const weigh = (files) => files.reduce((sum, { data }) => sum + data.length, 0);

// The one for the brain and a small one for the panel. A file that is no picture fails.
async function pack(file) {
  const [whole, small] = await redraw(file, within(LONGEST), within(SMALL));
  const png = file.type === 'image/jpeg' ? null : whole.toDataURL('image/png');
  return { url: png?.length < HEAVY ? png : jpeg(whole), small: jpeg(small) };
}

/**
 * The pictures and files that are picked, pasted or dropped while `open` says yes, and what went wrong with them.
 * `next` returns what was sent already and still waits for its turn.
 */
export function gather(open, next) {
  const pictures = shallowRef([]);
  const files = shallowRef([]);
  const piles = { pictures, files };
  const packing = ref(0);
  // Whether the dialog of the system is open.
  const picking = ref(false);
  const mishap = shallowRef(null);
  const over = ref(false);
  let sent = 0;

  const weight = () => (next() ? sent : 0) + weigh(files.value);
  const crowded = () => pictures.value.length + (next()?.pictures.length ?? 0) >= PICTURES;

  // What cannot be a picture goes along as a file.
  async function stow(file) {
    const { name, type } = file;
    if ((!type || type.startsWith('image/')) && !crowded()) {
      const picture = await pack(file).catch(() => null);
      if (picture && !crowded()) return void (pictures.value = [...pictures.value, picture]);
    }
    if (file.size > LARGEST) return { key: 'file.large', name };
    const data = await base64(file).catch(() => null);
    if (data === null) return { key: 'file.broken', name };
    if (weight() + data.length > TOGETHER) return { key: 'file.heavy', name };
    files.value = [...files.value, { name, kind: type, data }];
    return type.startsWith('image/') && crowded() ? { key: 'picture.most' } : null;
  }

  async function take(found) {
    const waiting = next();
    const there = pictures.value.length + files.value.length + (waiting ? waiting.pictures.length + waiting.files.length : 0);
    const room = Math.max(0, MOST - there - packing.value);
    mishap.value = found.length > room ? { key: 'file.most' } : null;
    const taken = found.slice(0, room);
    packing.value += taken.length;
    for (const file of taken) {
      mishap.value = (await stow(file)) ?? mishap.value;
      packing.value--;
    }
  }

  // The whole window listens, because a page opens whatever is dropped beside its field.
  const ears = {
    dragover(e) {
      if (!e.dataTransfer.types.includes('Files')) return;
      e.preventDefault();
      over.value = open();
      e.dataTransfer.dropEffect = over.value ? 'copy' : 'none';
    },
    dragleave: () => (over.value = false),
    drop(e) {
      over.value = false;
      if (!e.dataTransfer.types.includes('Files')) return;
      e.preventDefault();
      if (open()) take([...e.dataTransfer.files]);
    },
    paste(e) {
      const { files, types } = e.clipboardData;
      // Office programs add a picture of the text that was copied.
      if (!open() || !files.length || (types.includes('text/plain') && types.includes('text/html'))) return;
      e.preventDefault();
      take([...files]);
    },
  };
  onMounted(() => Object.entries(ears).forEach(([type, hear]) => window.addEventListener(type, hear)));
  onUnmounted(() => Object.entries(ears).forEach(([type, hear]) => window.removeEventListener(type, hear)));

  function drop(pile, i) {
    piles[pile].value = piles[pile].value.filter((_, at) => at !== i);
    mishap.value = null;
  }

  function clear() {
    pictures.value = [];
    files.value = [];
    mishap.value = null;
    picking.value = false;
  }

  /** Everything, for a wish that is sent. */
  function handOver() {
    sent = weight();
    const all = Object.entries(piles).map(([name, pile]) => [name, pile.value]).filter(([, pile]) => pile.length);
    clear();
    return Object.fromEntries(all);
  }

  return { pictures, files, packing, picking, mishap, over, take, drop, clear, handOver };
}
