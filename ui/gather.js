import { onMounted, onUnmounted, ref, shallowRef } from 'vue';
import { redraw } from '../src/redraw.js';

const MOST = 4;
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

// The one for the brain and a small one for the panel. A file that is no picture fails.
async function pack(file) {
  const [whole, small] = await redraw(file, within(LONGEST), within(SMALL));
  const png = file.type === 'image/jpeg' ? null : whole.toDataURL('image/png');
  return { url: png?.length < HEAVY ? png : jpeg(whole), small: jpeg(small) };
}

/** The pictures that are pasted or dropped while `open` says yes, and what went wrong with them. */
export function gather(open) {
  const pictures = shallowRef([]);
  const packing = ref(0);
  const mishap = ref('');
  const over = ref(false);

  async function take(files) {
    const room = MOST - pictures.value.length - packing.value;
    mishap.value = files.length > room ? 'picture.most' : '';
    const taken = files.slice(0, room);
    packing.value += taken.length;
    for (const file of taken) {
      try {
        const picture = await pack(file);
        pictures.value = [...pictures.value, picture];
      } catch {
        mishap.value = 'picture.broken';
      }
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

  function drop(i) {
    pictures.value = pictures.value.filter((_, at) => at !== i);
    mishap.value = '';
  }

  function clear() {
    pictures.value = [];
    mishap.value = '';
  }

  return { pictures, packing, mishap, over, drop, clear };
}
