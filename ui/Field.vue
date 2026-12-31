<script setup>
import { useTemplateRef } from 'vue';
import Act from './Act.vue';
import Files from './Files.vue';
import Quote from './Quote.vue';
import Shots from './Shots.vue';
import { sendOnEnter } from './enter.js';
import { vGrow } from './grow.js';
import { t } from './text.js';

// loot = what `gather` returns, and name = what the helper is called
const props = defineProps({
  loot: { type: Object, required: true },
  label: { type: String, required: true },
  button: { type: String, required: true },
  rows: { type: Number, default: 2 },
  hint: Boolean,
  name: String,
});
const emit = defineEmits(['send']);
const draft = defineModel({ type: String, required: true });
const about = defineModel('about', { type: Object });

const { pictures, files, packing, picking, mishap, over } = props.loot;
const field = useTemplateRef('field');
const dialog = useTemplateRef('dialog');
const vFocus = { mounted: (el) => el.focus({ preventScroll: true }) };

function takeOut(pile, i) {
  props.loot.drop(pile, i);
  field.value.focus();
}

function letGo() {
  about.value = null;
  field.value.focus();
}

function pick() {
  picking.value = true;
  dialog.value.click();
}

function picked() {
  picking.value = false;
  props.loot.take([...dialog.value.files]);
  // Picking the same file again would change nothing otherwise.
  dialog.value.value = '';
  field.value.focus();
}

function send(e) {
  const text = new FormData(e.target).get('q').trim();
  if (packing.value || !(text || pictures.value.length || files.value.length)) return;
  emit('send', { text, ...props.loot.handOver() });
}
</script>

<template>
  <Quote v-if="about" loose :about="about" :name="name" @remove="letGo" />
  <Shots v-if="pictures.length" loose :pictures="pictures.map((picture) => picture.small)" @remove="takeOut('pictures', $event)" />
  <Files v-if="files.length" loose :names="files.map((file) => file.name)" @remove="takeOut('files', $event)" />
  <form :class="['stacked', { over }]" @submit.prevent="send">
    <textarea ref="field" v-model="draft" v-focus v-grow name="q" :rows="rows" :aria-label="label" :placeholder="hint ? label : null" @keydown.enter="sendOnEnter"></textarea>
    <input ref="dialog" type="file" multiple hidden @change="picked" @cancel="picked" />
    <div class="row end">
      <Act glyph="File" :text="t('clip')" :aria-label="t('attach')" :title="t('attach')" class="clip" type="button" @click="pick" />
      <slot></slot>
      <Act glyph="SendTest" :text="button" class="primary" type="submit" :disabled="packing > 0" />
    </div>
  </form>
  <p v-if="mishap" class="said err" role="alert">{{ t(mishap.key, mishap) }}</p>
</template>
