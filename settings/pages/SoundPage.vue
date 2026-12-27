<script setup>
import { computed } from 'vue';
import { Card, FieldRow, FieldRowGroup, IconButton, TimeRangePicker } from '@glimstone/vue';
import { Select } from '@glimstone/vue/Select';
import { Slider } from '@glimstone/vue/Slider';
import { DONE } from '../../src/speaker.js';
import { change, poke } from '../../src/store.js';
import { GLYPHS } from '../glyphs.js';
import HonkRow from '../parts/HonkRow.vue';
import Switch from '../parts/Switch.vue';
import { state } from '../state.js';
import { t, theirs } from '../text.js';

const chimes = computed(() => [...DONE, 'none'].map((value) => ({ value, label: t().doneSounds[value] })));

function pick(doneSound) {
  change({ doneSound });
  poke('done');
}
</script>

<template>
  <Card :title="t().sound">
    <FieldRowGroup>
      <FieldRow :label="t().soundOn"><Switch name="sound" /></FieldRow>
      <template v-if="state.sound">
        <FieldRow :label="t().volume">
          <Slider :min="0" :max="100" :step="5" :format="(v) => `${v} %`" :model-value="state.volume" @update:model-value="change({ volume: $event })" />
        </FieldRow>
        <FieldRow :label="t().doneSound">
          <IconButton v-if="state.doneSound !== 'none'" :tip="t().show" :glyph="GLYPHS.SendTest" @click="poke('done')" />
          <Select :options="chimes" :model-value="state.doneSound" @update:model-value="pick" />
        </FieldRow>
        <HonkRow v-if="(state.helper ?? 'goose') === 'goose'" />
        <FieldRow :label="t().night" :hint="t().nightHint">
          <TimeRangePicker v-if="state.night" :minute-step="15" :text="theirs().timePicker" :model-value="state.nightHours" @update:model-value="$event?.every(Boolean) && change({ nightHours: $event })" />
          <Switch name="night" />
        </FieldRow>
      </template>
    </FieldRowGroup>
  </Card>
</template>
