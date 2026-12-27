<script setup>
import { t } from '../src/i18n.js';

defineProps({ pictures: { type: Array, required: true }, loose: Boolean });
const emit = defineEmits(['remove']);
</script>

<template>
  <ul class="shots">
    <li v-for="(picture, i) in pictures" :key="i">
      <img :src="picture" :alt="t('picture.yours')" />
      <button v-if="loose" type="button" :aria-label="t('picture.remove')" :title="t('picture.remove')" @click="emit('remove', i)">×</button>
    </li>
  </ul>
</template>
