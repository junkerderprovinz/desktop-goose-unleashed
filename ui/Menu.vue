<script setup>
import { t } from '../src/i18n.js';

// view = { name, errands: [id], sound, desktop }, the errands being the ones that make sense at the moment.
defineProps({ view: { type: Object, required: true } });
const emit = defineEmits(['act']);
const say = (act) => emit('act', { act });

const LABELS = { meme: 'bringMeme', note: 'bringNote', stick: 'throwStick', tidy: 'tidy' };
</script>

<template>
  <p>{{ view.name }}</p>
  <button v-for="id in view.errands" :key="id" @click="say(id)">{{ t(LABELS[id]) }}</button>
  <hr />
  <button @click="say('sound')">{{ t(view.sound ? 'soundOff' : 'soundOn') }}</button>
  <button @click="say('settings')">{{ t('settings') }}</button>
  <button v-if="view.desktop" @click="say('quit')">{{ t('quit') }}</button>
</template>
