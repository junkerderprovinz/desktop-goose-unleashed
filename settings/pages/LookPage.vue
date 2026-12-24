<script setup>
import { oledRefusal } from '@glimstone/core';
import { AccentChoice, Card, FieldRow, FieldRowGroup, LanguagePicker, Notice, Toggle, ToneChoice } from '@glimstone/vue';
import { change, language, spoken } from '../../src/store.js';
import Choice from '../parts/Choice.vue';
import { state } from '../state.js';
import { t, theirs } from '../text.js';

const { neutral, soft, strong } = theirs().tone;
</script>

<template>
  <Card :title="t().display">
    <Notice v-if="language() !== spoken()">{{ t().learning }}</Notice>
    <FieldRowGroup>
      <FieldRow :label="t().language">
        <LanguagePicker width="hug" :model-value="language()" @update:model-value="change({ language: $event })" />
      </FieldRow>
      <FieldRow :label="t().theme">
        <Choice :of="t().themes" :glyphs="{ dark: 'Moon', light: 'Sun', system: 'ThemeSystem' }" :model-value="state.theme" @update:model-value="change({ theme: $event })" />
      </FieldRow>
      <FieldRow :label="t().oled" :hint="t().oledHint">
        <Toggle :refused="oledRefusal(state.theme, { sentence: t().oledLight, ...t().themes })" :model-value="state.oled" @update:model-value="change({ oled: $event })" />
      </FieldRow>
      <FieldRow :label="theirs().tone.strength">
        <Choice
          :of="{ neutral, soft, strong }"
          :glyphs="{ neutral: 'ToneNeutral', soft: 'ToneSoft', strong: 'ToneStrong' }"
          :model-value="state.toneStrength"
          @update:model-value="change({ toneStrength: $event })"
        />
      </FieldRow>
      <FieldRow :label="t().shape">
        <Choice :of="t().shapes" :glyphs="{ round: 'CornerRound', soft: 'CornerSoft', square: 'CornerSquare' }" :model-value="state.shape" @update:model-value="change({ shape: $event })" />
      </FieldRow>
    </FieldRowGroup>
  </Card>
  <Card :title="t().colours">
    <FieldRowGroup>
      <FieldRow :label="t().accent">
        <AccentChoice :label="t().accent" :text="theirs().accentChoice" :model-value="state.accent || undefined" @update:model-value="change({ accent: $event ?? '' })" />
      </FieldRow>
      <FieldRow :label="theirs().tone.label" :hint="theirs().tone.hint">
        <ToneChoice :label="theirs().tone.label" :text="theirs().toneChoice" :model-value="state.tone || undefined" @update:model-value="change({ tone: $event ?? '' })" />
      </FieldRow>
    </FieldRowGroup>
  </Card>
</template>
