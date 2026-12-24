<script setup>
import { onBeforeUnmount, onMounted, useTemplateRef } from 'vue';

// Neither window brings its own way out by Escape, and both belong over the whole page.
defineOptions({ inheritAttrs: false });
defineProps({ window: { type: Object, required: true } });
const emit = defineEmits(['close']);

const shown = useTemplateRef('shown');
const onKey = (e) => e.key === 'Escape' && emit('close');
onMounted(() => {
  document.addEventListener('keydown', onKey);
  shown.value.card.focus();
});
onBeforeUnmount(() => document.removeEventListener('keydown', onKey));
</script>

<template>
  <Teleport to="body"><component :is="window" ref="shown" v-bind="$attrs" @close="emit('close')" /></Teleport>
</template>
