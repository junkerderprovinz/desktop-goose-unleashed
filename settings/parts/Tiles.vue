<script setup>
import { direction } from '../../src/store.js';
import Art from './Art.vue';

// Tiles with a picture of which one is chosen; the arrow keys move the choice.
const props = defineProps({ label: { type: String, required: true }, tiles: { type: Array, required: true } });
const chosen = defineModel({ type: String, default: null });

const forth = direction() === 'rtl' ? -1 : 1;
const STEPS = { ArrowRight: forth, ArrowDown: 1, ArrowLeft: -forth, ArrowUp: -1 };

function step(e, at) {
  const by = STEPS[e.key];
  if (!by) return;
  e.preventDefault();
  const next = (at + by + props.tiles.length) % props.tiles.length;
  chosen.value = props.tiles[next].id;
  e.currentTarget.parentElement.children[next].focus();
}
</script>

<template>
  <div role="radiogroup" :aria-label="label">
    <button
      v-for="({ id, title, sub, helper, pose }, at) in tiles"
      :key="id"
      type="button"
      role="radio"
      :aria-checked="id === chosen"
      :tabindex="id === chosen || (!chosen && at === 0) ? 0 : -1"
      class="glim-choice glim-choice--stacked tile"
      @click="chosen = id"
      @keydown="step($event, at)"
    >
      <span class="art"><Art :helper="helper" :pose="pose" /></span>
      <span>
        <span class="glim-choice-title">{{ title }}</span>
        <span class="glim-choice-sub">{{ sub }}</span>
      </span>
    </button>
  </div>
</template>
