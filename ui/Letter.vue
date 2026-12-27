<script setup>
import { computed } from 'vue';

const props = defineProps({ text: { type: String, required: true } });
const emit = defineEmits(['link']);

const paragraphs = computed(() =>
  props.text.split(/\n\s*\n/).map((text) => {
    const heading = text.startsWith('# ');
    // Every second piece is an address.
    return { heading, pieces: (heading ? text.slice(2) : text).split(/(https?:\/\/[^\s<>"]*[^\s<>".,;:!?)])/) };
  }),
);
</script>

<template>
  <component :is="p.heading ? 'h2' : 'p'" v-for="(p, i) in paragraphs" :key="i" class="said">
    <template v-for="(piece, n) in p.pieces" :key="n"><a v-if="n % 2" :href="piece" @click.prevent="emit('link', piece)">{{ piece }}</a><template v-else>{{ piece }}</template></template>
  </component>
</template>
