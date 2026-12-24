<script setup>
import { computed } from 'vue';
import { Notice } from '@glimstone/vue';
import { AGENTS } from '../agents.js';
import { fill, t } from '../text.js';

// What somebody should know about an agent's manners before connecting it.
const props = defineProps({ kind: { type: String, required: true }, name: { type: String, required: true } });

const agent = computed(() => AGENTS[props.kind]);
</script>

<template>
  <template v-if="agent">
    <Notice v-if="agent.asks !== 'all'" :tone="agent.asks === 'never' ? 'warn' : undefined">{{ fill(t().loose[agent.asks], { name }) }}</Notice>
    <Notice v-if="agent.tools === false">{{ fill(t().loose.noTools, { name }) }}</Notice>
  </template>
</template>
