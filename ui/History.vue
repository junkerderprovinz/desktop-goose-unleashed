<script setup>
import { computed, ref, shallowReactive, useTemplateRef, watch } from 'vue';
import { CONFIRM_ARMED_MS, confirmPress } from '@glimstone/core';
import { spoken } from '../src/store.js';
import { numberOf, talks } from '../src/talks.js';
import Act from './Act.vue';
import Answer from './Answer.vue';
import Files from './Files.vue';
import Made from './Made.vue';
import Quote from './Quote.vue';
import Said from './Said.js';
import Shots from './Shots.vue';
import { t } from './text.js';

// history = [{ at, talk, from, about, prompt, pictures, files, answer, made, failed, note }], where only a letter comes from
// somebody and what is older than the files has none. `about` is the message it answers
// name = what the helper is called
// talk = the number of the one in the bubble, and busy = what she is at while no other can take its place
const props = defineProps({ history: { type: Array, required: true }, name: String, talk: Number, busy: [String, Boolean] });
const emit = defineEmits(['link', 'forget', 'resume', 'answer']);

const format = new Intl.DateTimeFormat(spoken(), { dateStyle: 'medium', timeStyle: 'short' });
const number = new Intl.NumberFormat(spoken());

const entries = computed(() => talks(props.history));
const unfolded = shallowReactive(new Set());
const turn = (rounds) => unfolded.delete(rounds) || unfolded.add(rounds);
const waits = ([first]) => Boolean(props.busy) && numberOf(first) !== props.talk;

const title = ({ prompt, files }) => prompt || files?.join(', ') || t('picture.yours');
const own = (round) => ({ from: null, own: true, text: title(round) });
const hers = ({ answer, made = [] }) => ({ from: null, own: false, text: answer || made.map(({ file }) => file).join(', ') });
const letter = ({ from, prompt, answer }) => ({ from, own: false, text: [prompt, answer].filter(Boolean).join('\n\n') });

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
      <li v-for="(rounds, i) in entries" :key="i" :class="{ letter: rounds[0].from }">
        <template v-if="rounds[0].from">
          <small>{{ format.format(rounds[0].at) }} · {{ rounds[0].from }}</small>
          <h2 v-if="rounds[0].prompt">{{ rounds[0].prompt }}</h2>
          <Said :text="rounds[0].answer" @link="emit('link', $event)" />
          <blockquote v-if="rounds[0].note">{{ rounds[0].note }}</blockquote>
          <Answer :disabled="Boolean(busy)" :title="busy || null" @click="emit('answer', rounds, letter(rounds[0]))" />
        </template>
        <template v-else>
          <div class="head">
            <div>
              <small>{{ format.format(rounds.at(-1).at) }} · {{ t('history.rounds', { count: number.format(rounds.length) }) }}</small>
              <h2>
                <button class="fold" type="button" :aria-expanded="unfolded.has(rounds)" @click="turn(rounds)">
                  <svg viewBox="0 0 16 16"><path d="M6 3.5 10.5 8 6 12.5" /></svg><span>{{ title(rounds[0]) }}</span>
                </button>
              </h2>
            </div>
            <Act glyph="Resume" :text="t('history.resume')" type="button" :disabled="waits(rounds)" :title="waits(rounds) ? busy : null" @click="emit('resume', rounds)" />
          </div>
          <Quote v-if="rounds[0].about" :about="rounds[0].about" :name="name" />
          <Shots v-if="!unfolded.has(rounds) && !rounds[0].prompt && rounds[0].pictures.length" :pictures="rounds[0].pictures" />
          <template v-for="(round, n) in unfolded.has(rounds) ? rounds : []" :key="n">
            <Quote v-if="n && round.about" :about="round.about" :name="name" />
            <h2 v-if="n && round.prompt">{{ round.prompt }}</h2>
            <Shots v-if="round.pictures.length" :pictures="round.pictures" />
            <Files v-if="round.files?.length" :names="round.files" />
            <Answer :disabled="waits(rounds)" :title="waits(rounds) ? busy : null" @click="emit('answer', rounds, own(round))" />
            <Made v-for="made in round.made" :key="made.file" :made="made" />
            <Said :text="round.answer" :plain="round.failed" :class="{ err: round.failed }" @link="emit('link', $event)" />
            <Answer :disabled="waits(rounds)" :title="waits(rounds) ? busy : null" @click="emit('answer', rounds, hers(round))" />
          </template>
        </template>
      </li>
    </ol>
    <div class="row end">
      <Act ref="eraser" glyph="Trash" :text="t(asked ? 'history.really' : 'history.delete')" type="button" :class="{ armed: asked }" @click="forget" @blur="disarm" @keydown.escape="keep" />
    </div>
  </template>
</template>
