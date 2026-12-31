<script setup>
import { words } from './Said.js';
import { t } from './text.js';

// about = { from, own, text }, where only a letter comes from somebody, and name = what the helper is called
defineProps({ about: { type: Object, required: true }, name: String, loose: Boolean });
const emit = defineEmits(['remove']);
</script>

<template>
  <blockquote class="about">
    <small>{{ about.from ?? (about.own ? t('quote.you') : name) }}</small>
    <p>{{ words(about.text) }}</p>
    <button v-if="loose" type="button" :aria-label="t('quote.remove')" :title="t('quote.remove')" @click="emit('remove')">×</button>
  </blockquote>
</template>
