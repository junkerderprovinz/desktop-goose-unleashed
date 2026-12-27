<script setup>
import { computed } from 'vue';
import { Button, Card, FieldRow, FieldRowGroup, Notice } from '@glimstone/vue';
import { PRANKS_OF, WILD_OF, change, setMode } from '../../src/store.js';
import Choice from '../parts/Choice.vue';
import MemeRow from '../parts/MemeRow.vue';
import PrankRow from '../parts/PrankRow.vue';
import Switch from '../parts/Switch.vue';
import { state } from '../state.js';
import { t } from '../text.js';
import { useUpdates } from '../updates.js';

const helper = computed(() => state.value.helper ?? 'goose');
// Sir Booh spins where the goose pecks, and some pranks read differently when the raccoon plays them.
const words = (id) => {
  if (id === 'peck' && helper.value === 'booh') return 'twirl';
  const his = `${id}Raccoon`;
  return helper.value === 'raccoon' && t().prank[his] ? his : id;
};
const { about } = useUpdates();
const NEEDS = { windows: 'windows', tilt: 'screen' };
const possible = (id) => about.value.can[NEEDS[id]] ?? true;
const wear = (hat) => change({ hats: { ...state.value.hats, [helper.value]: hat } });
</script>

<template>
  <Card :title="t().pranks">
    <Notice v-if="state.mode === 'quiet'">
      {{ t().quietNotice }}
      <template #action><Button :label="t().quietAction" :label-key="null" @click="setMode('normal')" /></template>
    </Notice>
    <FieldRowGroup>
      <FieldRow :label="t().rate" :hint="t().rateHint">
        <Choice :of="t().rates" :model-value="state.rate" @update:model-value="change({ rate: $event })" />
      </FieldRow>
      <PrankRow id="chase" />
      <PrankRow v-for="id in PRANKS_OF[helper].filter((id) => id !== 'meme' && possible(id))" :id="id" :key="id" :text="words(id)" />
      <PrankRow id="meme" />
      <MemeRow :helper="helper" />
      <FieldRow v-if="state.brains.length" :label="t().ideas" :hint="t().ideasHint"><Switch name="ideas" /></FieldRow>
    </FieldRowGroup>
  </Card>
  <Card :title="t().wildPranks">
    <FieldRowGroup>
      <PrankRow v-for="id in WILD_OF[helper].filter(possible)" :id="id" :key="id" :text="words(id)" />
    </FieldRowGroup>
  </Card>
  <Card :title="t().extras">
    <FieldRowGroup>
      <FieldRow :label="t().hat" :hint="t().hatHint">
        <Choice :of="t().hats" :model-value="state.hats[helper]" @update:model-value="wear" />
      </FieldRow>
      <FieldRow :label="t().specialDays" :hint="t().specialDaysHint"><Switch name="specialDays" /></FieldRow>
      <FieldRow :label="t().steps" :hint="t().stepsHint"><Switch name="steps" /></FieldRow>
      <FieldRow :label="t().sleepy" :hint="t().sleepyHint"><Switch name="sleepy" /></FieldRow>
    </FieldRowGroup>
  </Card>
</template>
