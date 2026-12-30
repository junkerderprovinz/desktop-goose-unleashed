<script setup>
import drawings from './glyphs.json';
import { t } from './text.js';

defineProps({ names: { type: Array, required: true }, loose: Boolean });
const emit = defineEmits(['remove']);

// The ending says the most about a file, so a long name gives way in the middle.
function short(name) {
  const letters = [...name];
  return letters.length > 30 ? `${letters.slice(0, 18).join('')}…${letters.slice(-10).join('')}` : name;
}
</script>

<template>
  <ul class="files">
    <li v-for="(name, i) in names" :key="i" :title="name">
      <svg :viewBox="drawings.File.viewBox" aria-hidden="true" v-html="drawings.File.svg"></svg>
      <bdi>{{ short(name) }}</bdi>
      <button v-if="loose" type="button" :aria-label="t('file.remove', { name })" :title="t('file.remove', { name })" @click="emit('remove', i)">×</button>
    </li>
  </ul>
</template>
