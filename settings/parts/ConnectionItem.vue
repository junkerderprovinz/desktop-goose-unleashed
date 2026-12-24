<script setup>
import { computed, ref, shallowRef, useTemplateRef, watch } from 'vue';
import { confirmPress, watchArmed } from '@glimstone/core';
import { Badge, ConnectionRow } from '@glimstone/vue';
import { labelOf, sorry } from '../kinds.js';
import { t, theirs } from '../text.js';

const props = defineProps({
  item: { type: Object, required: true },
  kind: { type: Object, required: true },
  wording: { type: Object, required: true },
  active: Boolean,
  test: { type: Function, required: true },
  use: { type: Function, default: undefined },
});
const emit = defineEmits(['edit', 'remove']);

const label = computed(() => labelOf(props.kind, props.wording));
const status = computed(() => props.item.command || props.item.address || (props.item.name ? label.value : undefined));

const outcome = shallowRef({});
const state = ref('unchecked');
async function run() {
  outcome.value = { busy: true };
  state.value = 'unchecked';
  try {
    outcome.value = { tone: 'ok', title: await props.test(props.item) };
    state.value = 'ok';
  } catch (e) {
    outcome.value = { tone: 'danger', title: sorry(e, props.item.name || label.value) };
    state.value = 'fail';
  }
}

const row = useTemplateRef('row');
const asked = ref(false);
watch(asked, (on, _, onCleanup) => {
  if (on) onCleanup(watchArmed(row.value.$el.querySelector('[data-connection="remove"]'), () => (asked.value = false)));
});
function remove() {
  const press = confirmPress(asked.value);
  asked.value = press.armed;
  if (press.fire) emit('remove');
}
</script>

<template>
  <ConnectionRow
    ref="row"
    :name="item.name || label"
    :mark="kind.mark"
    :status="status"
    :state="state"
    :state-text="theirs().connectionRow"
    :actions="use && !active ? [{ id: 'use', label: t().use, labelKey: 'Compute', onClick: use }] : []"
    :test="outcome"
    :text="{ test: t().test, edit: t().edit, remove: asked ? t().reallyRemove : t().remove }"
    @test="run"
    @edit="emit('edit')"
    @remove="remove"
  >
    <template v-if="active" #badges><Badge tone="accent" size="small">{{ t().thinking }}</Badge></template>
  </ConnectionRow>
</template>
