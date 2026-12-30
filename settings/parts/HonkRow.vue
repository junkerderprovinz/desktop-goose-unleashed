<script setup>
import { onBeforeUnmount, ref, useTemplateRef } from 'vue';
import { Button, FieldRow } from '@glimstone/vue';
import { onPoke, ownHonks, poke, setOwnHonks } from '../../src/store.js';
import { t } from '../text.js';
import { desktop } from '../updates.js';

// Honks of the user's own, for anybody who has better ones lying around.
const own = ref(ownHonks().length);
const refused = ref(false);
const input = useTemplateRef('input');

const dataUrl = (file) =>
  new Promise((resolve) => {
    const reader = new FileReader();
    reader.onload = () => resolve(reader.result);
    reader.readAsDataURL(file);
  });

// The program says by itself what it cannot play, and a web view on Linux may never answer.
const plays = async (file) => desktop || new OfflineAudioContext(1, 1, 44100).decodeAudioData(await file.arrayBuffer()).then(() => true, () => false);

async function take(e) {
  const files = [...e.target.files];
  // Otherwise the browser says nothing when the same file is chosen again.
  e.target.value = '';
  if (!files.length) return;
  refused.value = !files.every((f) => f.type.startsWith('audio/')) || files.reduce((sum, f) => sum + f.size, 0) > 1024 * 1024;
  if (!refused.value) refused.value = (await Promise.all(files.map(plays))).includes(false);
  if (refused.value) return;
  keep(await Promise.all(files.map(dataUrl)));
  poke('honk');
}

function keep(honks) {
  setOwnHonks(honks);
  own.value = honks.length;
}

onBeforeUnmount(onPoke(({ unheard }) => {
  if (!unheard) return;
  keep(ownHonks().filter((_, i) => !unheard.includes(i)));
  refused.value = true;
}));
</script>

<template>
  <FieldRow :label="t().ownHonk" :hint="t().ownHonkHint">
    <Button v-if="own > 0" :label="t().dropHonk" :label-key="null" @click="keep([])" />
    <Button :label="refused ? t().badHonk : t().chooseHonk" label-key="Upload" :tone="refused ? 'warn' : undefined" @click="input.click()" />
    <input ref="input" type="file" accept="audio/*" multiple hidden @change="take" />
  </FieldRow>
</template>
