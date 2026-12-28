<script setup>
import { t } from '../src/i18n.js';

// view = { names: { goose, booh, raccoon } }
defineProps({ view: { type: Object, required: true } });
const emit = defineEmits(['act']);
const pick = (helper) => emit('act', { act: 'pick', helper });
</script>

<template>
  <h2>{{ t('pickTitle') }}</h2>
  <div class="tiles">
    <button @click="pick('goose')"><span class="art"><span class="sprite"></span></span>{{ view.names.goose }}</button>
    <button @click="pick('booh')"><span class="art"><img src="booh/idle.webp" alt="" /></span>{{ view.names.booh }}</button>
    <button @click="pick('raccoon')"><span class="art"><img src="raccoon/front.webp" alt="" /></span>{{ view.names.raccoon }}</button>
  </div>
  <p>{{ t('pickHint') }}</p>
</template>
