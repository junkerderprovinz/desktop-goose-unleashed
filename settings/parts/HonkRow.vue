<script setup>
import { ref, useTemplateRef } from 'vue';
import { Button, FieldRow } from '@glimstone/vue';
import { ownHonks, poke, setOwnHonks } from '../../src/store.js';
import { t } from '../text.js';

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

async function take(e) {
  const files = [...e.target.files];
  if (!files.length) return;
  refused.value = !files.every((f) => f.type.startsWith('audio/')) || files.reduce((sum, f) => sum + f.size, 0) > 1024 * 1024;
  if (refused.value) return;
  setOwnHonks(await Promise.all(files.map(dataUrl)));
  own.value = files.length;
  poke('honk');
}

function drop() {
  setOwnHonks([]);
  own.value = 0;
}
</script>

<template>
  <FieldRow :label="t().ownHonk" :hint="t().ownHonkHint">
    <Button v-if="own > 0" :label="t().dropHonk" :label-key="null" @click="drop" />
    <Button :label="refused ? t().badHonk : t().chooseHonk" label-key="Upload" :tone="refused ? 'warn' : undefined" @click="input.click()" />
    <input ref="input" type="file" accept="audio/*" multiple hidden @change="take" />
  </FieldRow>
</template>
