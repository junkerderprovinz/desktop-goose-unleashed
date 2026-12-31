<script setup>
import { t } from './text.js';

// The corner and the two edges of a box that is pulled larger. grip = [x, y] says how far the corner goes for each
// pixel the box grows, and in which direction. zoom() = pixels of the screen for each pixel of the page.
// The size is [width, height], each of them empty until somebody picks one.
const props = defineProps({
  box: { type: Object, default: null },
  grip: { type: Array, required: true },
  zoom: { type: Function, required: true },
});
const size = defineModel({ type: Array, required: true });
const emit = defineEmits(['done']);
const now = () => [props.box.offsetWidth, props.box.offsetHeight];

const LEAST = [280, 150];
const STEP = 24;

// A side nobody pulls at has no number in `by`.
function grow(from, by) {
  size.value = from.map((was, i) => (by[i] === null ? size.value[i] : Math.round(Math.max(LEAST[i], was + by[i]))));
}

// The screen may have been too small for what was asked.
function settle() {
  size.value = now().map((room, i) => size.value[i] && Math.min(size.value[i], room));
  emit('done');
}

function reset() {
  size.value = [];
  emit('done');
}

// WebKitGTK repeats the pointer after the window moved, counted from where the window was before, and may merge that
// with real moves.
const moved = (e) => e.pointerType !== 'mouse' || e.movementX || e.movementY;

function pull(e, x, y) {
  if (e.button !== 0) return;
  const el = e.currentTarget;
  const { screenX, screenY } = e;
  const [from, [gx, gy]] = [now(), props.grip.map((way) => way * props.zoom())];
  const over = new AbortController();
  const { signal } = over;
  el.setPointerCapture(e.pointerId);
  el.addEventListener('pointermove', (to) => {
    const last = moved(to) ? to : to.getCoalescedEvents?.().findLast(moved);
    if (last) grow(from, [x ? (last.screenX - screenX) / gx : null, y ? (last.screenY - screenY) / gy : null]);
  }, { signal });
  const end = () => {
    over.abort();
    if (size.value.some(Boolean)) settle();
  };
  for (const type of ['pointerup', 'pointercancel']) el.addEventListener(type, end, { signal });
}

const ARROWS = { ArrowLeft: [-1, 0], ArrowRight: [1, 0], ArrowUp: [0, -1], ArrowDown: [0, 1] };

function nudge(e) {
  const way = ARROWS[e.key];
  if (!way) return;
  e.preventDefault();
  grow(now(), way.map((d, i) => (d ? d * STEP * Math.sign(props.grip[i]) : null)));
  emit('done');
}
</script>

<template>
  <div :class="['grips', { left: grip[0] < 0, top: grip[1] < 0 }]" @mousedown.prevent @dblclick="reset">
    <span class="grip x" @pointerdown="pull($event, 1, 0)"></span>
    <span class="grip y" @pointerdown="pull($event, 0, 1)"></span>
    <button class="grip corner" type="button" :aria-label="t('resize')" :title="t('resize')" @pointerdown="pull($event, 1, 1)" @keydown="nudge" @keydown.enter="reset">
      <svg viewBox="0 0 12 12"><path d="M9.5 1.5 1.5 9.5M9.5 6 6 9.5" /></svg>
    </button>
  </div>
</template>
