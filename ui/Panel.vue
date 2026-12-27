<script setup>
import { computed, ref, useTemplateRef, watch } from 'vue';
import { t } from '../src/i18n.js';
import { settings } from '../src/store.js';
import Grips from './Grips.vue';

// view = { phase: 'lock'|'ask'|'work'|'done'|'letter', name, prompt, log, confirm, result, failed, examples, demo, wrongPassword, letter }
// log = [{ kind: 'step'|'say', label, text, status: 'run'|'wait'|'ok'|'skip', unasked }]
// confirm = { label, path, detail } or null
// letter = { from, title, text, state: 'open'|'sending'|'failed' } or null
const props = defineProps({ view: { type: Object, required: true }, outline: { type: String, default: '' }, grip: { type: Array, default: () => [1, 1] } });
const emit = defineEmits(['act']);
const say = (act, more) => emit('act', { act, ...more });

const MARKS = { wait: '?', ok: '✓', skip: '○' };

const heading = computed(() => {
  const { phase, confirm, failed } = props.view;
  if (confirm) return { look: 'wait', text: t('waiting') };
  if (phase === 'done') return { look: 'done', text: t(failed ? 'failed' : 'done') };
  return { look: 'work', text: t('working') };
});

// A running step and an open question move or wait on their own, everything else would look asleep.
const thinking = computed(() => {
  const { phase, confirm, log } = props.view;
  return phase === 'work' && !confirm && !log.some((entry) => entry.status === 'run');
});

function send(e) {
  const text = new FormData(e.target).get('q').trim();
  if (text) say('send', { text });
}
const unlock = (e) => say('password', { text: new FormData(e.target).get('password') });

function sendOnEnter(e) {
  // While a word of Japanese or Chinese is being picked, Enter belongs to it. WebKit only tells by the 229.
  if (e.shiftKey || e.isComposing || e.keyCode === 229) return;
  e.preventDefault();
  e.target.form.requestSubmit();
}

const vFocus = { mounted: (el) => el.focus() };

const size = ref(settings.bubble);
const look = computed(() => {
  const [wide, high] = size.value;
  return { class: { high }, style: { '--wide': wide && `${wide}px`, '--high': high && `${high}px` } };
});

// The steps are followed to the last one, but an answer is read from its first line.
const talk = useTemplateRef('talk');
watch([() => JSON.stringify(props.view), talk], ([, el]) => {
  if (props.view.phase === 'letter') return;
  el.scrollTop = el.querySelector('.result')?.offsetTop - el.querySelector('header').offsetHeight || el.scrollHeight;
}, { flush: 'post' });

const note = ref('');
watch(() => props.view.phase, () => (note.value = ''));
watch(() => note.value !== '', (on) => props.view.phase === 'letter' && say('writes', { on }));
const paragraphs = computed(() =>
  props.view.letter.text.split(/\n\s*\n/).map((text) => {
    const heading = text.startsWith('# ');
    // Every second piece is an address.
    return { heading, pieces: (heading ? text.slice(2) : text).split(/(https?:\/\/[^\s<>"]*[^\s<>".,;:!?)])/) };
  }),
);
</script>

<template>
  <svg><path :d="outline" /></svg>
  <div ref="talk" :class="['talk', view.phase, look.class]" :style="look.style">
    <header>
      <span v-if="view.phase === 'lock'" class="title">{{ t('password') }}</span>
      <span v-else-if="view.phase === 'ask'" class="title"><small>{{ view.name }}</small>{{ t('ask') }}</span>
      <span v-else-if="view.phase === 'letter'" class="title"><small>{{ view.letter.from }}</small>{{ view.letter.title }}</span>
      <span v-else class="title"><span :class="['state', heading.look]">{{ heading.text }}</span></span>
      <button class="x" :aria-label="t('close')" @click="say('close')">×</button>
    </header>

    <template v-if="view.phase === 'lock'">
      <form @submit.prevent="unlock">
        <input v-focus type="password" name="password" :aria-label="t('password')" />
        <button class="primary" type="submit">{{ t('send') }}</button>
      </form>
      <p v-if="view.wrongPassword" class="said err">{{ t('wrongPassword') }}</p>
    </template>

    <template v-else-if="view.phase === 'ask'">
      <form @submit.prevent="send">
        <textarea v-focus name="q" rows="2" :aria-label="t('ask')" @keydown.enter="sendOnEnter"></textarea>
        <button class="primary" type="submit">{{ t('send') }}</button>
      </form>
      <div class="chips">
        <button v-for="(example, i) in view.examples" :key="i" type="button" @click="say('example', { i })">{{ example }}</button>
      </div>
      <p v-if="view.demo" class="demo">{{ t('demo') }}</p>
    </template>

    <template v-else-if="view.phase === 'letter'">
      <component :is="p.heading ? 'h2' : 'p'" v-for="(p, i) in paragraphs" :key="i" class="said">
        <template v-for="(piece, n) in p.pieces" :key="n"><a v-if="n % 2" :href="piece" @click.prevent="say('link', { url: piece })">{{ piece }}</a><template v-else>{{ piece }}</template></template>
      </component>
      <form class="note" @submit.prevent="say('read', { note: note.trim() })">
        <textarea v-model="note" rows="2" :aria-label="t('letter.note')" :placeholder="t('letter.note')" @keydown.enter="sendOnEnter"></textarea>
        <p v-if="view.letter.state === 'failed'" class="said err" role="alert">{{ t('letter.failed') }}</p>
        <div class="row end">
          <button class="primary" type="submit" :disabled="view.letter.state === 'sending'">{{ t(note.trim() ? 'letter.send' : 'letter.read') }}</button>
        </div>
      </form>
    </template>

    <template v-else>
      <h2>{{ view.prompt }}</h2>
      <div class="log">
        <template v-for="(entry, i) in view.log" :key="i">
          <p v-if="entry.kind === 'say'" class="said">{{ entry.text }}</p>
          <ol v-else class="steps">
            <li :class="entry.status">
              <i><span v-if="entry.status === 'run'" class="spin"></span><template v-else>{{ MARKS[entry.status] }}</template></i>
              <span>{{ entry.label }} <em v-if="entry.status === 'skip'">{{ t('skipped') }}</em> <em v-if="entry.unasked">{{ t('unasked') }}</em></span>
            </li>
          </ol>
        </template>
      </div>
      <p v-if="thinking" class="dots" aria-hidden="true"><i></i><i></i><i></i></p>
      <div v-if="view.confirm" class="confirm">
        <strong>{{ t('confirmTitle') }}</strong>
        <p>{{ view.confirm.label }}</p>
        <p v-if="view.confirm.path" class="path">{{ view.confirm.path }}</p>
        <pre v-if="view.confirm.detail">{{ view.confirm.detail }}</pre>
        <div class="row">
          <button class="primary" @click="say('allow')">{{ t('allow') }}</button>
          <button @click="say('deny')">{{ t('deny') }}</button>
          <button @click="say('trust')">{{ t('allowAll') }}</button>
        </div>
      </div>
      <p v-if="view.phase === 'done'" :class="['said', 'result', { err: view.failed }]">{{ view.result }}</p>
      <div v-if="view.phase === 'work'" class="row end"><button @click="say('stop')">{{ t('stop') }}</button></div>
      <div v-else class="row end">
        <button class="primary" @click="say('new')">{{ t('newTask') }}</button>
        <button @click="say('close')">{{ t('close') }}</button>
      </div>
    </template>
  </div>
  <Grips v-model="size" :box="talk" :grip="grip" @done="say('resize', { size })" />
</template>
