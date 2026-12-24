<script setup>
import { FieldRow, IconButton, Toggle } from '@glimstone/vue';
import { change, poke } from '../../src/store.js';
import { GLYPHS } from '../glyphs.js';
import { state } from '../state.js';
import { t } from '../text.js';

const props = defineProps({ id: { type: String, required: true }, text: { type: String, default: (props) => props.id } });

const allow = (on) => change({ pranks: { ...state.value.pranks, [props.id]: on } });
</script>

<template>
  <FieldRow :label="t().prank[text][0]" :hint="t().prank[text][1]">
    <IconButton v-if="id !== 'chase'" :tip="t().show" :glyph="GLYPHS.SendTest" @click="poke(`prank:${id}`)" />
    <Toggle :model-value="state.pranks[id]" @update:model-value="allow" />
  </FieldRow>
</template>
