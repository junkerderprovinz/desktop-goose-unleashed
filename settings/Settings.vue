<script>
let lastPage = 'general';
</script>

<script setup>
import { computed, onBeforeUnmount, ref } from 'vue';
import { Notice, SettingsNav } from '@glimstone/vue';
import { onPoke } from '../src/store.js';
import { GLYPHS } from './glyphs.js';
import AppPage from './pages/AppPage.vue';
import BrainPage from './pages/BrainPage.vue';
import CalendarPage from './pages/CalendarPage.vue';
import GeneralPage from './pages/GeneralPage.vue';
import InfoPage from './pages/InfoPage.vue';
import LookPage from './pages/LookPage.vue';
import PranksPage from './pages/PranksPage.vue';
import SoundPage from './pages/SoundPage.vue';
import { t } from './text.js';

const PAGES = { general: GeneralPage, look: LookPage, pranks: PranksPage, sound: SoundPage, brain: BrainPage, calendar: CalendarPage, app: AppPage, info: InfoPage };
const GROUPS = {
  basics: { general: 'TabGeneral', look: 'TabLook' },
  pest: { pranks: 'MotionWild', sound: 'FileAudio' },
  work: { brain: 'Compute', calendar: 'Calendar' },
  rest: { app: 'TabApp', info: 'TabInfo' },
};

const chosen = ref(lastPage);
const page = computed({
  get: () => chosen.value,
  set(id) {
    if (id) lastPage = id;
    chosen.value = id;
  },
});
const groups = Object.entries(GROUPS).map(([id, pages]) => ({
  title: t().groups[id],
  items: Object.entries(pages).map(([p, glyph]) => ({ id: p, label: t().pages[p], glyph: GLYPHS[glyph] })),
}));

const unsaved = ref('');
onBeforeUnmount(onPoke((news) => (unsaved.value = news.unsaved ?? unsaved.value)));
</script>

<template>
  <SettingsNav v-model="page" :label="t().title" :groups="groups">
    <Notice v-if="unsaved" tone="fail">{{ t().unsaved.replace('{reason}', unsaved) }}</Notice>
    <div class="pages"><component :is="PAGES[page]" v-if="page" /></div>
  </SettingsNav>
</template>
