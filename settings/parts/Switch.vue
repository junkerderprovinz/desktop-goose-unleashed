<script setup>
import { Toggle } from '@glimstone/vue';
import { change } from '../../src/store.js';
import { state } from '../state.js';

defineProps({ name: { type: String, required: true } });
</script>

<template>
  <Toggle :model-value="state[name]" @update:model-value="change({ [name]: $event })" />
</template>
