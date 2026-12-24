<script setup>
import { ref, useTemplateRef, watch } from 'vue';
import { Button, FieldRow } from '@glimstone/vue';
import { addMemes, clearMemes, ownMemes } from '../../src/store.js';
import { t } from '../text.js';

const props = defineProps({ helper: { type: String, required: true } });

const count = ref(0);
const input = useTemplateRef('input');

const recount = async () => (count.value = (await ownMemes(props.helper)).length);
watch(() => props.helper, recount, { immediate: true });

const add = (e) => addMemes(props.helper, [...e.target.files]).then(recount);
const clear = () => clearMemes(props.helper).then(recount);
</script>

<template>
  <FieldRow :label="t().ownMemes[helper]" :hint="t().ownMemesHint[helper]">
    <Button v-if="count > 0" :label="t().clearMemes.replace('{count}', count)" :label-key="null" @click="clear" />
    <Button :label="t().addMemes" label-key="Upload" @click="input.click()" />
    <input ref="input" type="file" accept="image/*" multiple hidden @change="add" />
  </FieldRow>
</template>
