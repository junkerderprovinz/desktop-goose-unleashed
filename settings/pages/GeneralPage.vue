<script setup>
import { computed } from 'vue';
import { Card, FieldRow, FieldRowGroup, TextField } from '@glimstone/vue';
import { HELPERS, NAMES, change, setMode } from '../../src/store.js';
import Switch from '../parts/Switch.vue';
import Tiles from '../parts/Tiles.vue';
import { state } from '../state.js';
import { t } from '../text.js';
import { desktop, useUpdates } from '../updates.js';

const { about } = useUpdates();
const POSE = { quiet: 'blink', normal: 'carry', steroids: 'knife' };

const modes = computed(() => {
  const { helper } = state.value;
  const words = { booh: t().modesBooh, raccoon: t().modesRaccoon }[helper] ?? t().modes;
  return Object.entries(words).map(([id, [title, sub]]) => ({ id, title, sub, helper, pose: POSE[id] }));
});
const helpers = computed(() => HELPERS.map((id) => ({ id, title: state.value.names[id] || NAMES[id], sub: t()[`${id}Sub`], helper: id, pose: id === 'raccoon' ? 'front' : 'idle' })));

const named = computed(() => state.value.helper ?? 'goose');
const name = computed({
  get: () => state.value.names[named.value],
  set: (text) => change({ names: { ...state.value.names, [named.value]: text } }),
});
</script>

<template>
  <Card :title="t().mode">
    <Tiles class="modes" :label="t().mode" :tiles="modes" :model-value="state.mode" @update:model-value="setMode" />
  </Card>
  <Card :title="t().helper">
    <Tiles class="helpers" :label="t().helper" :tiles="helpers" :model-value="state.helper" @update:model-value="change({ helper: $event })" />
    <FieldRow :label="t().name" :hint="t().nameHint">
      <TextField v-model="name" :placeholder="NAMES[named]" maxlength="24" />
    </FieldRow>
  </Card>
  <Card v-if="desktop" :title="t().start">
    <FieldRowGroup>
      <FieldRow :label="t().autostart" :hint="t().autostartHint"><Switch name="autostart" /></FieldRow>
      <FieldRow v-if="about.can.fullScreen" :label="t().fullscreen" :hint="about.wayland ? `${t().fullscreenHint} ${t().fullscreenWayland}` : t().fullscreenHint"><Switch name="fullscreen" /></FieldRow>
    </FieldRowGroup>
  </Card>
</template>
