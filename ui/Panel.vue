<script setup>
import { computed, ref, shallowRef, useTemplateRef, watch } from 'vue';
import { settings } from '../src/store.js';
import Act from './Act.vue';
import { sendOnEnter } from './enter.js';
import Field from './Field.vue';
import Files from './Files.vue';
import Grips from './Grips.vue';
import History from './History.vue';
import { numberOf } from '../src/talks.js';
import { gather } from './gather.js';
import { vGrow } from './grow.js';
import Made from './Made.vue';
import Quote from './Quote.vue';
import Said from './Said.js';
import Shots from './Shots.vue';
import { t } from './text.js';

// view = { phase: 'lock'|'ask'|'work'|'done'|'letter', name, talk, earlier, about, prompt, pictures, files, next, log, draft, thoughts, confirm, result, failed, demo, wrongPassword, letter }
// talk = the number of the talk in the history
// about = { from, own, text } or null is the message from the history that the task answers
// earlier = [{ about, prompt, pictures, files, answer, made, failed }], and next = { about, prompt, pictures, files } or null
// waits for the end of the task. Of the files these are the names
// log = [{ kind: 'step'|'say'|'told'|'picture', label, text, status: 'run'|'wait'|'ok'|'skip', unasked, file, url }]
// draft = what there is of the answer so far, and thoughts = what the brain says to itself on the way
// confirm = { label, path, detail, note } or null
// letter = { from, title, text, state: 'open'|'sending'|'failed' } or null
// book = { read, clear } keeps the history
// zoom() = pixels of the screen for each pixel of the page
const props = defineProps({
  view: { type: Object, required: true },
  outline: { type: String, default: '' },
  grip: { type: Array, default: () => [1, 1] },
  book: { type: Object, required: true },
  zoom: { type: Function, default: () => 1 },
});
const emit = defineEmits(['act']);
const say = (act, more) => emit('act', { act, ...more });
const follow = (url) => say('link', { url });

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

const past = shallowRef(null);
const clock = useTemplateRef('clock');
const turnBack = async () => (past.value = past.value ? null : await props.book.read());

async function forget() {
  await props.book.clear();
  past.value = [];
  clock.value.focus();
}

function resume(rounds) {
  const talk = numberOf(rounds[0]);
  // The bubble knows more of its own talk than the history does.
  if (talk === props.view.talk) past.value = null;
  else say('resume', { talk, rounds });
}

function answer(rounds, message) {
  about.value = message;
  if (!message.from) resume(rounds);
  else if (props.view.phase === 'ask') past.value = null;
  else say('new');
}

const talks = () => ['work', 'done'].includes(props.view.phase);
const loot = gather(() => (props.view.phase === 'ask' || talks()) && !past.value, () => props.view.next);
const { pictures, files, picking, mishap } = loot;

// The history puts the field away, and what is in there has to be there again afterwards.
const draft = ref('');
const note = ref('');
// The message the next wish answers.
const about = shallowRef(null);

function send(wish) {
  say('send', about.value ? { ...wish, about: about.value } : wish);
  draft.value = '';
  about.value = null;
}

function startOver() {
  about.value = null;
  say('new');
}
const unlock = (e) => say('password', { text: new FormData(e.target).get('password') });

// Without a task she asks for it on her own, and must not catch what is typed into the page around her.
const vFocus = { mounted: (el, { value }) => value && el.focus() };

// What somebody pulled at keeps that size as long as it is there. After that the width counts as a limit, and the height
// only for the field a wish is written in, because a short answer would leave most of it empty.
const most = ref(settings.bubble[0]);
const tall = ref(settings.bubble[1]);
const kept = () => (props.view.phase === 'ask' && tall.value ? [undefined, tall.value] : []);
const size = ref(kept());
const look = computed(() => {
  const [wide, high] = size.value;
  const px = (n) => n && `${n}px`;
  return { class: { wide, high }, style: { '--most': px(most.value), '--wide': px(wide), '--high': px(high) } };
});

function keepSize() {
  const [wide, high] = size.value;
  if (!size.value.length) most.value = tall.value = undefined;
  most.value = wide ?? most.value;
  if (props.view.phase === 'ask') tall.value = high ?? tall.value;
  say('keep', { settings: { bubble: tall.value ? [most.value ?? null, tall.value] : most.value ? [most.value] : [] } });
}

const pulled = computed(() => Boolean(most.value) || size.value.some(Boolean));

// The button goes away with the click, and the keyboard would be left without a place.
function fit() {
  size.value = [];
  keepSize();
  (talk.value.querySelector('textarea, input[type="password"]') ?? clock.value).focus({ preventScroll: true });
}

// The next question comes up right under the pointer, where a double click or a key held down would answer it unread.
function takeOnce(e) {
  if (e.detail < 2 && !e.repeat) return;
  e.preventDefault();
  e.stopPropagation();
}

const open = ref(settings.thoughts);
function unfold() {
  open.value = !open.value;
  say('keep', { settings: { thoughts: open.value } });
}

watch(() => props.view.phase, (phase, before) => {
  note.value = '';
  // She may get done with a task in the middle of a sentence.
  if (talks() && ['work', 'done'].includes(before)) return;
  size.value = kept();
  // An old talk came back or a letter is answered, and what was typed may be meant for that.
  if (phase === 'done' || about.value) return;
  draft.value = '';
  loot.clear();
});
// Whoever looks something up still has to see the question or the answer that comes in.
watch([() => props.view.phase, () => Boolean(props.view.confirm), () => props.view.talk], () => (past.value = null));
// She stays as long as something is not sent yet, or is still being picked.
const writes = () => (talks() ? Boolean(draft.value || about.value || pictures.value.length || files.value.length || picking.value) : note.value !== '');
watch(writes, (on) => (talks() || props.view.phase === 'letter') && say('writes', { on }));

// The steps are followed to the last one, but an answer is read from its first line. Whoever scrolls away from one that
// is still being written stays there.
// Getters, because a shallow ref given as it is counts as changed with every view that is sent again.
const talk = useTemplateRef('talk');
let left = 0;
let grew = false;
watch([() => JSON.stringify(props.view), () => talk.value, () => past.value], ([, el, history], [, , before]) => {
  if (history) return void (history === before || (el.scrollTop = 0));
  if (props.view.phase === 'letter' || (!before && props.view.phase === 'done' && writes())) return;
  const grows = grew || Boolean(props.view.draft);
  grew = Boolean(props.view.draft);
  if (!before && grows && !props.view.confirm && el.scrollTop !== left) return;
  settle();
}, { flush: 'post' });

// A picture that was made belongs to the answer, so that begins there. With a message to answer the field matters more.
function settle() {
  const el = talk.value;
  const start = !about.value && el.querySelector(props.view.phase === 'done' ? '.log .made, .result' : '.draft');
  el.scrollTop = start?.offsetTop - el.querySelector('header').offsetHeight || el.scrollHeight;
  left = el.scrollTop;
}
// Until a picture is loaded it takes no room.
const grown = (e) => e.target.closest('.log .made') && talk.value.scrollTop === left && settle();

// Pulled small, the panel has no room for what comes along and the field at once.
watch([() => pictures.value.length + files.value.length, mishap], ([many, wrong]) => {
  if (wrong) talk.value.querySelector('.err')?.scrollIntoView({ block: 'nearest' });
  else if (many) talk.value.scrollTop = talks() ? talk.value.scrollHeight : 0;
}, { flush: 'post' });
</script>

<template>
  <svg><path :d="outline" /></svg>
  <div ref="talk" :class="['talk', view.phase, look.class]" :style="look.style" @load.capture="grown">
    <header>
      <span v-if="past" class="title">{{ t('history.title') }}</span>
      <span v-else-if="view.phase === 'lock'" class="title">{{ t('password') }}</span>
      <span v-else-if="view.phase === 'ask'" class="title"><small>{{ view.name }}</small>{{ t('ask') }}</span>
      <span v-else-if="view.phase === 'letter'" class="title"><small>{{ view.letter.from }}</small>{{ view.letter.title }}</span>
      <span v-else class="title"><span :class="['state', heading.look]">{{ heading.text }}</span></span>
      <button v-if="pulled" class="small fit" type="button" :aria-label="t('fit')" :title="t('fit')" @click="fit">
        <svg viewBox="0 0 16 16"><path d="M6 2.5V6H2.5M10 2.5V6h3.5M6 13.5V10H2.5M10 13.5V10h3.5" /></svg>
      </button>
      <button v-if="['ask', 'work', 'done'].includes(view.phase)" ref="clock" class="small clock" type="button" :aria-label="t('history.title')" :title="t('history.title')" :aria-pressed="Boolean(past)" @click="turnBack">
        <svg viewBox="0 0 16 16"><path d="M2.5 3v3h3M2.8 6A5.6 5.6 0 1 1 2.4 8.6M8 5v3.2l2.2 1.4" /></svg>
      </button>
      <button class="x" :aria-label="t('close')" @click="say('close')">×</button>
    </header>

    <History v-if="past" :history="past" :name="view.name" :talk="view.talk" :busy="view.phase === 'work' && heading.text" @resume="resume" @answer="answer" @link="follow" @forget="forget" />

    <template v-else-if="view.phase === 'lock'">
      <form @submit.prevent="unlock">
        <input v-focus="Boolean(view.prompt || view.pictures?.length || view.files?.length)" type="password" name="password" :aria-label="t('password')" />
        <Act glyph="SendTest" :text="t('send')" class="primary" type="submit" />
      </form>
      <p v-if="view.wrongPassword" class="said err">{{ t('wrongPassword') }}</p>
    </template>

    <template v-else-if="view.phase === 'ask'">
      <Field v-model="draft" v-model:about="about" :name="view.name" :loot="loot" :label="t('ask')" :button="t('send')" @send="send" />
      <p v-if="view.demo" class="demo">{{ t('demo') }}</p>
    </template>

    <template v-else-if="view.phase === 'letter'">
      <Said :text="view.letter.text" @link="follow" />
      <form class="note" @submit.prevent="say('read', { note: note.trim() })">
        <textarea v-model="note" v-grow rows="2" :aria-label="t('letter.note')" :placeholder="t('letter.note')" @keydown.enter="sendOnEnter"></textarea>
        <p v-if="view.letter.state === 'failed'" class="said err" role="alert">{{ t('letter.failed') }}</p>
        <div class="row end">
          <Act v-bind="note.trim() ? { glyph: 'SendTest', text: t('letter.send') } : { glyph: 'Confirm', text: t('letter.read') }" class="primary" type="submit" :disabled="view.letter.state === 'sending'" />
        </div>
      </form>
    </template>

    <template v-else>
      <section v-for="(exchange, i) in view.earlier" :key="i" class="earlier">
        <Quote v-if="exchange.about" :about="exchange.about" :name="view.name" />
        <h2 v-if="exchange.prompt">{{ exchange.prompt }}</h2>
        <Shots v-if="exchange.pictures.length" :pictures="exchange.pictures" />
        <Files v-if="exchange.files?.length" :names="exchange.files" />
        <Made v-for="made in exchange.made" :key="made.file" :made="made" />
        <Said :text="exchange.answer" :plain="exchange.failed" :class="{ err: exchange.failed }" @link="follow" />
      </section>
      <Quote v-if="view.about" :about="view.about" :name="view.name" />
      <h2 v-if="view.prompt">{{ view.prompt }}</h2>
      <Shots v-if="view.pictures?.length" :pictures="view.pictures" />
      <Files v-if="view.files?.length" :names="view.files" />
      <div v-if="view.thoughts" class="thoughts">
        <button class="fold" type="button" :aria-expanded="open" @click="unfold">
          <svg viewBox="0 0 16 16"><path d="M6 3.5 10.5 8 6 12.5" /></svg>{{ t('thoughts') }}
        </button>
        <Said v-if="open" :text="view.thoughts" @link="follow" />
      </div>
      <div class="log">
        <template v-for="(entry, i) in view.log" :key="i">
          <Said v-if="entry.kind === 'say'" :text="entry.text" @link="follow" />
          <h2 v-else-if="entry.kind === 'told'">{{ entry.text }}</h2>
          <Made v-else-if="entry.kind === 'picture'" :made="entry" />
          <ol v-else class="steps">
            <li :class="entry.status">
              <i><span v-if="entry.status === 'run'" class="spin"></span><template v-else>{{ MARKS[entry.status] }}</template></i>
              <span>{{ entry.label }} <em v-if="entry.status === 'skip'">{{ t('skipped') }}</em> <em v-if="entry.unasked">{{ t('unasked') }}</em></span>
            </li>
          </ol>
        </template>
      </div>
      <Said v-if="view.draft" class="draft" :text="view.draft" @link="follow" />
      <p v-if="thinking" class="dots" aria-hidden="true"><i></i><i></i><i></i></p>
      <div v-if="view.confirm" class="confirm" @click.capture="takeOnce" @keydown.enter.capture="takeOnce">
        <strong>{{ t('confirmTitle') }}</strong>
        <p>{{ view.confirm.label }}</p>
        <p v-if="view.confirm.path" class="path">{{ view.confirm.path }}</p>
        <pre v-if="view.confirm.detail">{{ view.confirm.detail }}</pre>
        <p v-if="view.confirm.note">{{ view.confirm.note }}</p>
        <div class="row end">
          <Act glyph="Reject" :text="t('deny')" @click="say('deny')" />
          <Act glyph="StopAsking" :text="t('allowAll')" @click="say('trust')" />
          <Act glyph="Confirm" :text="t('allow')" class="primary" @click="say('allow')" />
        </div>
      </div>
      <Said v-if="view.phase === 'done'" :class="['result', { err: view.failed }]" :text="view.result" :plain="view.failed" @link="follow" />
      <section v-if="view.next" class="next">
        <small>{{ t('next') }}</small>
        <Quote v-if="view.next.about" :about="view.next.about" :name="view.name" />
        <h2 v-if="view.next.prompt">{{ view.next.prompt }}</h2>
        <Shots v-if="view.next.pictures.length" :pictures="view.next.pictures" />
        <Files v-if="view.next.files.length" :names="view.next.files" />
      </section>
      <div class="reply">
        <Field v-model="draft" v-model:about="about" :name="view.name" hint :rows="1" :loot="loot" :label="t(view.confirm ? 'sayInstead' : 'writeBack')" :button="t('letter.send')" @send="send">
          <Act v-if="view.phase === 'work'" glyph="Stop" :text="t('stop')" :title="t('stop')" type="button" @click="say('stop')" />
          <template v-else>
            <Act glyph="Add" :text="t('newTask')" :title="t('newTask')" type="button" @click="startOver" />
            <Act glyph="Close" :text="t('close')" :title="t('close')" type="button" @click="say('close')" />
          </template>
        </Field>
      </div>
    </template>
  </div>
  <Grips v-model="size" :box="talk" :grip="grip" :zoom="zoom" @done="keepSize" />
</template>
