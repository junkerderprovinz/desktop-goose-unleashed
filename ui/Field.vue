<script setup>
import { useTemplateRef } from 'vue';
import { t } from '../src/i18n.js';
import Act from './Act.vue';
import Shots from './Shots.vue';
import { sendOnEnter } from './enter.js';

// loot = what `gather` returns
const props = defineProps({
  loot: { type: Object, required: true },
  label: { type: String, required: true },
  button: { type: String, required: true },
  rows: { type: Number, default: 2 },
  hint: Boolean,
});
const emit = defineEmits(['send']);
const draft = defineModel({ type: String, required: true });

const { pictures, packing, mishap, over } = props.loot;
const field = useTemplateRef('field');
const vFocus = { mounted: (el) => el.focus({ preventScroll: true }) };

function takeOut(i) {
  props.loot.drop(i);
  field.value.focus();
}

function send(e) {
  const text = new FormData(e.target).get('q').trim();
  if (packing.value || !(text || pictures.value.length)) return;
  emit('send', pictures.value.length ? { text, pictures: pictures.value } : { text });
}
</script>

<template>
  <Shots v-if="pictures.length" loose :pictures="pictures.map((picture) => picture.small)" @remove="takeOut" />
  <form :class="{ over, stacked: $slots.default }" @submit.prevent="send">
    <textarea ref="field" v-model="draft" v-focus name="q" :rows="rows" :aria-label="label" :placeholder="hint ? label : null" @keydown.enter="sendOnEnter"></textarea>
    <div class="row end">
      <slot></slot>
      <Act glyph="SendTest" :text="button" class="primary" type="submit" :disabled="packing > 0" />
    </div>
  </form>
  <p v-if="mishap" class="said err" role="alert">{{ t(mishap) }}</p>
</template>
