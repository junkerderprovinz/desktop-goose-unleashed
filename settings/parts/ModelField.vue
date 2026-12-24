<script setup>
import { computed, shallowRef, watch } from 'vue';
import { TextField } from '@glimstone/vue';
import { Select } from '@glimstone/vue/Select';
import { agent } from '../../src/agent.js';
import { t } from '../text.js';

// Offers what the connection has. Where it keeps no list, the name is typed.
const props = defineProps({ item: { type: Object, required: true }, needed: Boolean });
const model = defineModel({ type: String, required: true });

const found = shallowRef([]);
watch(
  [() => props.item.address, () => props.item.key, () => props.item.client],
  (_, __, onCleanup) => {
    let gone = false;
    const later = setTimeout(async () => {
      const list = await agent.models(props.item).catch(() => []);
      if (!gone) found.value = list;
    }, 500);
    onCleanup(() => {
      gone = true;
      clearTimeout(later);
    });
  },
  { immediate: true },
);

const placeholder = props.needed ? t().modelPick : t().modelPlaceholder;
const options = computed(() => {
  const names = [...new Set([...found.value, model.value].filter(Boolean))].sort();
  const listed = names.map((value) => ({ value, label: value }));
  return props.needed ? listed : [{ value: '', label: placeholder }, ...listed];
});
</script>

<template>
  <TextField v-if="!found.length" v-model="model" :placeholder="needed ? undefined : placeholder" />
  <Select v-else :options="options" :placeholder="placeholder" :model-value="needed && !model ? null : model" @update:model-value="model = $event" />
</template>
