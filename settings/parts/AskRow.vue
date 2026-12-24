<script setup>
import { computed, ref, useTemplateRef, watch } from 'vue';
import { watchArmed } from '@glimstone/core';
import { Button, FieldRow } from '@glimstone/vue';
import { change } from '../../src/store.js';
import { state } from '../state.js';
import { t } from '../text.js';
import Choice from './Choice.vue';

// Letting her off the leash takes a second press, like everything that cannot be undone. The
// question stands on a button of its own, because a narrow window folds the choices into a list.
const armed = ref(false);
const question = useTemplateRef('question');
watch(question, (el, _, onCleanup) => el && onCleanup(watchArmed(el, () => (armed.value = false))));

const ask = computed({
  get: () => state.value.ask,
  set(next) {
    armed.value = next === 'never';
    if (next !== 'never') change({ ask: next });
  },
});

function free() {
  armed.value = false;
  change({ ask: 'never' });
}
</script>

<template>
  <FieldRow :label="t().ask" :hint="ask === 'never' ? t().neverHint : t().askHint">
    <span v-if="armed" ref="question"><Button :label="t().reallyNever" :label-key="null" tone="accent" @click="free" /></span>
    <Choice v-model="ask" :of="t().asks" />
  </FieldRow>
</template>
