<script setup>
import { Button, Card, FieldRow, FieldRowGroup, Selector, TimePicker } from '@glimstone/vue';
import { agent } from '../../src/agent.js';
import { Problem } from '../../src/socket.js';
import { change, poke } from '../../src/store.js';
import { CALENDARS, FEEDS } from '../kinds.js';
import ConnectionsCard from '../parts/ConnectionsCard.vue';
import Switch from '../parts/Switch.vue';
import { state } from '../state.js';
import { t, theirs } from '../text.js';

const WEEK = 7 * 24 * 60 * 60_000;
const LEADS = [5, 10, 15, 30].map((minutes) => ({ id: minutes, label: String(minutes) }));

async function countEvents(calendar) {
  const now = Date.now();
  const { events, troubles } = await agent.agenda([calendar], now, now + WEEK);
  if (troubles.length) throw new Problem(troubles[0].problem, troubles[0].params);
  return t().eventsFound.replace('{n}', events.length);
}

async function countEntries(feed) {
  const { feeds, troubles } = await agent.news([feed]);
  if (troubles.length) throw new Problem(troubles[0].problem, troubles[0].params);
  return t().entriesFound.replace('{n}', feeds[0].notices.length);
}
</script>

<template>
  <ConnectionsCard
    :title="t().calendars"
    :kinds="CALENDARS"
    :wording="t().calendarWindow"
    :empty="t().noCalendars"
    art="calendar"
    :list="state.calendars"
    :test="countEvents"
    @change="change({ calendars: $event })"
  />
  <ConnectionsCard
    :title="t().feeds"
    :kinds="FEEDS"
    :wording="t().feedWindow"
    :empty="t().noFeeds"
    art="brain"
    :list="state.feeds"
    :test="countEntries"
    @change="change({ feeds: $event })"
  />
  <Card :title="t().remind">
    <FieldRowGroup>
      <FieldRow :label="t().lead">
        <Selector inline activation="manual" :items="LEADS" :model-value="state.lead" @update:model-value="change({ lead: $event })" />
      </FieldRow>
      <FieldRow :label="t().stubborn" :hint="t().stubbornHint"><Switch name="stubborn" /></FieldRow>
      <FieldRow :label="t().digest" :hint="t().digestHint">
        <TimePicker v-if="state.digest" :minute-step="15" :text="theirs().timePicker" :model-value="state.digestAt" @update:model-value="$event && change({ digestAt: $event })" />
        <Switch name="digest" />
      </FieldRow>
    </FieldRowGroup>
    <div class="foot">
      <Button :label="t().tryIt" label-key="Notifications" @click="poke('remind')" />
    </div>
  </Card>
  <Card :title="t().useful" :hint="t().usefulHint">
    <FieldRowGroup>
      <FieldRow :label="t().water" :hint="t().waterHint"><Switch name="water" /></FieldRow>
      <FieldRow :label="t().breaks" :hint="t().breaksHint"><Switch name="breaks" /></FieldRow>
      <FieldRow :label="t().home" :hint="t().homeHint">
        <TimePicker v-if="state.home" :minute-step="15" :text="theirs().timePicker" :model-value="state.homeAt" @update:model-value="$event && change({ homeAt: $event })" />
        <Switch name="home" />
      </FieldRow>
    </FieldRowGroup>
  </Card>
</template>
