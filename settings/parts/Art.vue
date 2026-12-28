<script setup>
import { computed } from 'vue';

const props = defineProps({ helper: { type: String, default: null }, pose: { type: String, required: true } });

const assets = new URL('..', import.meta.url).href;

// Column and row in the sprite sheet of the overlay.
const POSES = { idle: [0, 2], blink: [1, 2], honk: [2, 2], carry: [0, 1], knife: [2, 3] };

const POSED = { front: 'front', idle: 'idle', blink: 'blink', carry: 'loot', knife: 'angry' };
const raccoon = computed(() => `${assets}raccoon/${POSED[props.pose]}.webp`);
const ghost = computed(() => `${assets}booh/${['idle', 'blink'].includes(props.pose) ? 'idle' : 'wave'}.webp`);
const sprite = computed(() => {
  const [col, row] = POSES[props.pose];
  return { backgroundImage: `url(${assets}goose.webp)`, backgroundPosition: `${-col * 92}px ${-row * 100}px` };
});
</script>

<template>
  <img v-if="helper === 'booh'" :class="['ghost-art', { big: pose === 'knife' }]" :src="ghost" alt="" />
  <img v-else-if="helper === 'raccoon'" :class="['raccoon-art', { big: pose === 'knife' }]" :src="raccoon" alt="" />
  <span v-else class="pose" :style="sprite" />
</template>
