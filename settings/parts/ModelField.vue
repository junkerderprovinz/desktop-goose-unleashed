<script setup>
import { computed, ref, shallowRef, watch } from 'vue';
import { TextField } from '@glimstone/vue';
import { Select } from '@glimstone/vue/Select';
import { sorry } from '../kinds.js';
import { t } from '../text.js';

// Offers what the connection has. Where it keeps no list, the name is typed.
const props = defineProps({
  item: { type: Object, required: true },
  name: { type: String, required: true },
  list: { type: Function, required: true },
  needed: Boolean,
});
const model = defineModel({ type: String, required: true });

const found = shallowRef([]);
const trouble = ref('');
// Nobody has to hear that the address offered at the start does not answer.
const offered = props.item.address;
const isGiven = ({ id, key, address }) => Boolean(id || key || address !== offered);
watch(
  [() => props.item.address, () => props.item.key, () => props.item.client],
  (_, __, onCleanup) => {
    let gone = false;
    const later = setTimeout(async () => {
      const { list, error } = await props.list(props.item).then((list) => ({ list }), (error) => ({ list: [], error }));
      if (gone) return;
      found.value = list;
      trouble.value = error && isGiven(props.item) ? sorry(error, props.name) : '';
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
  <TextField v-if="!found.length" v-model="model" :placeholder="needed ? undefined : placeholder" :error="trouble" />
  <Select v-else :options="options" :placeholder="placeholder" :model-value="needed && !model ? null : model" @update:model-value="model = $event" />
</template>
