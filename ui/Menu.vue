<script setup>
import { computed } from 'vue';
import { t } from '../src/i18n.js';

// view = { name, acts: [id], sound }, the acts being the ones that make sense at the moment.
const props = defineProps({ view: { type: Object, required: true } });
const emit = defineEmits(['act']);
const say = (act) => emit('act', { act });

const LABELS = { meme: 'bringMeme', note: 'bringNote', stick: 'throwStick', tidy: 'tidy' };
const TOYS = ['crumbs', 'laser', 'ball', 'cage'];

const errands = computed(() => props.view.acts.filter((id) => LABELS[id]));
const toys = computed(() => props.view.acts.filter((id) => TOYS.includes(id)));
</script>

<template>
  <p>{{ view.name }}</p>
  <button v-for="id in errands" :key="id" @click="say(id)">{{ t(LABELS[id]) }}</button>
  <template v-if="toys.length">
    <hr v-if="errands.length" />
    <p>{{ t('toys') }}</p>
    <button v-for="id in toys" :key="id" @click="say(id)">{{ t(`toy.${id}`) }}</button>
  </template>
  <hr />
  <button @click="say('sound')">{{ t(view.sound ? 'soundOff' : 'soundOn') }}</button>
  <button @click="say('settings')">{{ t('settings') }}</button>
  <button v-if="view.acts.includes('quit')" @click="say('quit')">{{ t('quit') }}</button>
</template>
