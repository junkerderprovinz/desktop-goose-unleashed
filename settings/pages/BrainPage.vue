<script setup>
import { Card, ConnectionRow, FieldRow, FieldRowGroup, TextField } from '@glimstone/vue';
import { agent } from '../../src/agent.js';
import { change } from '../../src/store.js';
import { BRAINS, KNIGHTSIGHT, onServer, PAINTERS, TOOLS } from '../kinds.js';
import AskRow from '../parts/AskRow.vue';
import ConnectionsCard from '../parts/ConnectionsCard.vue';
import Switch from '../parts/Switch.vue';
import { state } from '../state.js';
import { t } from '../text.js';

function keepBrains(brains) {
  const { brains: before, brain } = state.value;
  const added = brains.length > before.length && brains.at(-1);
  // Another kind in the place of a brain comes with an id of its own.
  const place = brains.length === before.length ? before.findIndex((b) => b.id === brain) : 0;
  const thinking = added || (brains.find((b) => b.id === brain) ?? brains[place]);
  change({ brains, brain: thinking?.id });
}
// Only on Windows KnightSight can show the whole desk, elsewhere somebody shares one window.
const { userAgent } = navigator;
function sightHint() {
  if (userAgent.includes('Windows')) return t().sightHint;
  const needs = userAgent.includes('Linux') ? ` ${t().toolWindow.needs.replace('{name}', 'GTK 4, python3-gi')}` : '';
  return t().sightShared + needs;
}

const greet = async (brain) => (await agent.greet(brain)) || t().someoneHome;
const visit = (painter) => agent.painters(painter).then(() => t().someoneHome);
const knock = async (tool) => t().toolsFound.replace('{n}', (await agent.knock(tool)).length);
</script>

<template>
  <ConnectionsCard
    :title="t().brain"
    :hint="t().brainHint"
    :kinds="BRAINS"
    :wording="t().brainWindow"
    :empty="t().noBrain"
    art="brain"
    :list="state.brains"
    :active="state.brain"
    :use="(brain) => change({ brain })"
    :test="greet"
    @change="keepBrains"
  />
  <ConnectionsCard
    :title="t().painter"
    :hint="t().painterHint"
    :kinds="PAINTERS"
    :wording="{ ...t().brainWindow, ...t().painterWindow }"
    :empty="t().noPainter"
    art="brain"
    single
    :list="state.painter ? [state.painter] : []"
    :test="visit"
    @change="change({ painter: $event[0] ?? null })"
  />
  <ConnectionsCard
    :title="t().tools"
    :hint="t().toolsHint"
    :kinds="TOOLS"
    :wording="t().toolWindow"
    :empty="onServer || !state.sight ? t().noTools : undefined"
    art="tools"
    :list="state.tools"
    :test="knock"
    @change="change({ tools: $event })"
  >
    <template v-if="!onServer" #default>
      <ConnectionRow :name="KNIGHTSIGHT.label" :mark="KNIGHTSIGHT.mark" :status="sightHint()" :text="{}">
        <template #control><Switch name="sight" :label="KNIGHTSIGHT.label" hide-label /></template>
      </ConnectionRow>
    </template>
  </ConnectionsCard>
  <Card :title="t().leash">
    <FieldRowGroup>
      <AskRow />
      <FieldRow :label="t().folder" :hint="t().folderHint">
        <TextField mono :model-value="state.folder" @update:model-value="change({ folder: $event })" />
      </FieldRow>
    </FieldRowGroup>
  </Card>
</template>
