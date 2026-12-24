<script setup>
import { computed } from 'vue';
import { Selector } from '@glimstone/vue';
import { GLYPHS } from '../glyphs.js';

// The labels by id, and the glyphs of those that have one.
const props = defineProps({ of: { type: Object, required: true }, glyphs: { type: Object, default: () => ({}) } });
const chosen = defineModel({ type: String, required: true });

const items = computed(() => Object.entries(props.of).map(([id, label]) => ({ id, label, glyph: GLYPHS[props.glyphs[id]] })));
</script>

<template>
  <Selector v-model="chosen" inline activation="manual" :items="items" />
</template>
