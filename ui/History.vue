<script setup>
import { ref, useTemplateRef, watch } from 'vue';
import { CONFIRM_ARMED_MS, confirmPress } from '@glimstone/core';
import { t } from '../src/i18n.js';
import { spoken } from '../src/store.js';
import Act from './Act.vue';
import Letter from './Letter.vue';
import Shots from './Shots.vue';

// history = [{ at, from, prompt, pictures, answer, failed, note }], where only a letter comes from somebody
defineProps({ history: { type: Array, required: true } });
const emit = defineEmits(['link', 'forget']);

const format = new Intl.DateTimeFormat(spoken(), { dateStyle: 'medium', timeStyle: 'short' });

const eraser = useTemplateRef('eraser');
const asked = ref(false);
const disarm = () => (asked.value = false);
// GlimStone's own watchArmed listens on the document, where every press inside the shadow root of a web page
// looks like one beside the button.
watch(asked, (on, _, onCleanup) => {
  if (!on) return;
  const timer = setTimeout(disarm, CONFIRM_ARMED_MS);
  const press = (e) => e.composedPath().includes(eraser.value.$el) || disarm();
  window.addEventListener('pointerdown', press, true);
  onCleanup(() => {
    clearTimeout(timer);
    window.removeEventListener('pointerdown', press, true);
  });
});

function forget() {
  const press = confirmPress(asked.value);
  asked.value = press.armed;
  if (press.fire) emit('forget');
}

function keep(e) {
  if (!asked.value) return;
  e.stopPropagation();
  disarm();
}
</script>

<template>
  <p v-if="!history.length" class="said none">{{ t('history.none') }}</p>
  <template v-else>
    <ol class="history">
      <li v-for="(exchange, i) in history" :key="i" :class="{ letter: exchange.from }">
        <small>{{ format.format(exchange.at) }}<template v-if="exchange.from"> · {{ exchange.from }}</template></small>
        <h2 v-if="exchange.prompt">{{ exchange.prompt }}</h2>
        <Shots v-if="exchange.pictures.length" :pictures="exchange.pictures" />
        <Letter v-if="exchange.from" :text="exchange.answer" @link="emit('link', $event)" />
        <p v-else :class="['said', { err: exchange.failed }]">{{ exchange.answer }}</p>
        <blockquote v-if="exchange.note">{{ exchange.note }}</blockquote>
      </li>
    </ol>
    <div class="row end">
      <Act ref="eraser" glyph="Trash" :text="t(asked ? 'history.really' : 'history.delete')" type="button" :class="{ armed: asked }" @click="forget" @blur="disarm" @keydown.escape="keep" />
    </div>
  </template>
</template>
