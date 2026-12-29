<script setup>
import drawings from './glyphs.json';

defineProps({ glyph: { type: String, required: true }, text: { type: String, required: true } });
</script>

<template>
  <button class="act"><svg :viewBox="drawings[glyph].viewBox" aria-hidden="true" v-html="drawings[glyph].svg"></svg><span>{{ text }}</span></button>
</template>
