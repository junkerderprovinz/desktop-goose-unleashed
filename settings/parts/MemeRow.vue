<script setup>
import { ref, useTemplateRef, watch } from 'vue';
import { Button, FieldRow } from '@glimstone/vue';
import { addMemes, clearMemes, ownMemes } from '../../src/store.js';
import { t } from '../text.js';

const props = defineProps({ helper: { type: String, required: true } });

const count = ref(0);
const refused = ref(false);
const input = useTemplateRef('input');

const recount = async () => (count.value = (await ownMemes(props.helper)).length);
watch(() => props.helper, recount, { immediate: true });

async function opens(file) {
  const picture = new Image();
  picture.src = URL.createObjectURL(file);
  try {
    await picture.decode();
    return true;
  } catch {
    return false;
  } finally {
    URL.revokeObjectURL(picture.src);
  }
}

async function add(e) {
  const files = [...e.target.files];
  e.target.value = '';
  const good = await Promise.all(files.map(opens));
  refused.value = good.includes(false);
  await addMemes(props.helper, files.filter((_, i) => good[i]));
  await recount();
}

const clear = () => clearMemes(props.helper).then(recount);
</script>

<template>
  <FieldRow :label="t().ownMemes[helper]" :hint="t().ownMemesHint[helper]">
    <Button v-if="count > 0" :label="t().clearMemes.replace('{count}', count)" :label-key="null" @click="clear" />
    <Button :label="refused ? t().badMeme : t().addMemes" label-key="Upload" :tone="refused ? 'warn' : undefined" @click="input.click()" />
    <input ref="input" type="file" accept="image/*" multiple hidden @change="add" />
  </FieldRow>
</template>
