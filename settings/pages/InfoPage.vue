<script setup>
import { computed, h, ref } from 'vue';
import { COFFEE_BUTTON_SVG } from '@glimstone/core/appMarks';
import { BrandMark, CoffeeDialog, InfoTile } from '@glimstone/vue';
import { COFFEE, PAYPAL } from '../giving.js';
import { GLYPHS } from '../glyphs.js';
import CryptoWindow from '../parts/CryptoWindow.vue';
import Giving from '../parts/Giving.vue';
import { t, theirs } from '../text.js';
import { INSTALLER, REPO, VERSION, desktop, openUrl, useUpdates } from '../updates.js';

const NAME = 'Desktop Goose Unleashed';
const { about: updates, state, check, install, restart, setAuto } = useUpdates();
const giving = ref('');

const { about, help } = t();
const { versionCard, componentsCard } = theirs();

const version = computed(() => {
  const { able, auto } = updates.value;
  return {
    text: versionCard,
    name: NAME,
    version: VERSION,
    repoUrl: REPO,
    route: able ? 'install' : 'guide',
    state: state.value,
    onCheck: check,
    onUpdate: install,
    onRestart: restart,
    guideUrl: `${REPO}#updating`,
    onWhatsNew: () => openUrl(`${REPO}/releases/tag/v${state.value.version ?? VERSION}`),
    autoUpdate: able && auto,
    'onUpdate:autoUpdate': setAuto,
    autoRefused: able ? undefined : t().cannotSelf[desktop ? 'packed' : 'server'],
    openUrl,
  };
});

const { inside, sightHint, sightShared } = t();
const row = (name, version, repo, hint, kind = 'tool') => ({ name, version, repoUrl: `https://github.com/${repo}`, kind, hint });
const rows = [];
if (!desktop) {
  rows.push(row('Docker CLI', __DOCKER__, 'docker/cli', inside.docker), row('uv', __UV__, 'astral-sh/uv', inside.uv));
} else {
  const windows = navigator.userAgent.includes('Windows');
  rows.push(row('KnightSight', __KNIGHTSIGHT__, 'junkerderprovinz/knightsight', windows ? sightHint : sightShared));
  if (windows) rows.push(row('PommelPorter', INSTALLER, 'junkerderprovinz/pommelporter', componentsCard.installer, 'installer'));
}
const components = { text: componentsCard, name: NAME, rows, openUrl };

const helpCard = { text: help, repoUrl: REPO, repoGlyph: GLYPHS.GitHub, discordUrl: 'https://discord.gg/XpMW5dgVRa', discordGlyph: GLYPHS.Discord, openUrl };
const aboutCard = {
  text: about,
  coffeeArt: () => h(BrandMark, { svg: COFFEE_BUTTON_SVG }),
  onCoffee: () => (giving.value = 'coffee'),
  paypalGlyph: GLYPHS.PayPal,
  onPaypal: () => openUrl(PAYPAL),
  cryptoGlyph: GLYPHS.Bitcoin,
  onCrypto: () => (giving.value = 'crypto'),
};
const coffee = { title: 'Buy Me a Coffee', closeLabel: t().window.close };
</script>

<template>
  <InfoTile :version="version" :components="components" :help="helpCard" :about="aboutCard" />
  <Giving v-if="giving === 'coffee'" :window="CoffeeDialog" :widget-url="COFFEE" :text="coffee" @close="giving = ''" />
  <CryptoWindow v-if="giving === 'crypto'" @close="giving = ''" />
</template>
