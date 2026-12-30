<script setup>
import { computed } from 'vue';
import { direction } from '../src/store.js';
import drawings from './glyphs.json';
import { t } from './text.js';

// view = { name, acts: [id], sound, mode }, the acts being the ones that make sense at the moment.
const props = defineProps({ view: { type: Object, required: true } });
const emit = defineEmits(['act']);
const say = (act) => emit('act', { act });

const LABELS = { meme: 'bringMeme', note: 'bringNote', stick: 'throwStick', tidy: 'tidy' };
const TOYS = ['crumbs', 'laser', 'ball', 'cage'];
const MODES = { quiet: 'MotionOff', normal: 'MotionSubtle', steroids: 'MotionWild' };

const errands = computed(() => props.view.acts.filter((id) => LABELS[id]));
const toys = computed(() => props.view.acts.filter((id) => TOYS.includes(id)));
const modes = computed(() => props.view.acts.filter((id) => MODES[id]));

// A choice closes the menu, so the arrow keys only move the focus.
function step(e) {
  const forth = direction() === 'rtl' ? -1 : 1;
  const by = { ArrowRight: forth, ArrowDown: 1, ArrowLeft: -forth, ArrowUp: -1 }[e.key];
  if (!by) return;
  e.preventDefault();
  const all = [...e.currentTarget.children];
  all.at((all.indexOf(e.target) + by) % all.length).focus();
}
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
  <div v-if="modes.length" class="modes" role="radiogroup" :aria-label="t('mode')" @keydown="step">
    <button
      v-for="id in modes"
      :key="id"
      type="button"
      role="radio"
      :aria-checked="id === view.mode"
      :tabindex="id === view.mode ? 0 : -1"
      :aria-label="t(`modes.${id}`)"
      :title="t(`modes.${id}`)"
      @click="say(id)"
    >
      <svg :viewBox="drawings[MODES[id]].viewBox" aria-hidden="true" v-html="drawings[MODES[id]].svg"></svg>
    </button>
  </div>
  <button @click="say('sound')">{{ t(view.sound ? 'soundOff' : 'soundOn') }}</button>
  <button @click="say('settings')">{{ t('settings') }}</button>
  <button v-if="view.acts.includes('quit')" @click="say('quit')">{{ t('quit') }}</button>
</template>
