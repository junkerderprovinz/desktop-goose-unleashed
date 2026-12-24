<script setup>
import { Card, FieldRow, FieldRowGroup, TimeRangePicker } from '@glimstone/vue';
import { Slider } from '@glimstone/vue/Slider';
import { change } from '../../src/store.js';
import HonkRow from '../parts/HonkRow.vue';
import Switch from '../parts/Switch.vue';
import { state } from '../state.js';
import { t, theirs } from '../text.js';
</script>

<template>
  <Card :title="t().sound">
    <FieldRowGroup>
      <FieldRow :label="t().soundOn"><Switch name="sound" /></FieldRow>
      <template v-if="state.sound">
        <FieldRow :label="t().volume">
          <Slider :min="0" :max="100" :step="5" :format="(v) => `${v} %`" :model-value="state.volume" @update:model-value="change({ volume: $event })" />
        </FieldRow>
        <HonkRow v-if="state.helper !== 'booh'" />
        <FieldRow :label="t().night" :hint="t().nightHint">
          <TimeRangePicker v-if="state.night" :minute-step="15" :text="theirs().timePicker" :model-value="state.nightHours" @update:model-value="change({ nightHours: $event })" />
          <Switch name="night" />
        </FieldRow>
      </template>
    </FieldRowGroup>
  </Card>
</template>
