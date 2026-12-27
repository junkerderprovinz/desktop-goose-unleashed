<script setup>
import { computed, ref, shallowRef, useTemplateRef, watch } from 'vue';
import { confirmPress, watchArmed } from '@glimstone/core';
import { Badge, ConnectionRow } from '@glimstone/vue';
import { labelOf, sorry } from '../kinds.js';
import { t, theirs } from '../text.js';
import { troubles } from '../troubles.js';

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

const failed = (error) => ({ tone: 'danger', title: sorry(error, props.item.name || label.value) });
const trouble = computed(() => troubles.value.find(({ id }) => id === props.item.id));
const tested = shallowRef(null);
const outcome = computed(() => tested.value ?? (trouble.value ? failed({ ...trouble.value, id: trouble.value.problem }) : {}));
const state = computed(() => ({ ok: 'ok', danger: 'fail' })[outcome.value.tone] ?? 'unchecked');

async function run() {
  const running = { busy: true };
  tested.value = running;
  const found = await props.test(props.item).then((title) => ({ tone: 'ok', title }), failed);
  // An edit in the meantime has made this answer worthless.
  if (tested.value === running) tested.value = found;
}
// Every change of the settings makes new objects, so only what is in them counts.
watch(() => JSON.stringify(props.item), () => (tested.value = null));
watch(() => JSON.stringify(trouble.value), (news) => news && (tested.value = null));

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
