<script setup>
import { ref } from 'vue';
import { copyText } from '@glimstone/core';
import { DOCKER_SVG } from '@glimstone/core/appMarks';
import { t } from '../text.js';
import Build from './Build.vue';

const RUN = 'docker run -d --name desktop-goose-unleashed -p 5173:5173 -v /path/to/appdata:/config -e GOOSE_PASSWORD=change-me -e GOOSE_SITES=https://dash.example.com junkerderprovinz/desktop-goose-unleashed:latest';

const copied = ref(false);
async function copy() {
  copied.value = await copyText(RUN);
  setTimeout(() => (copied.value = false), 1800);
}
</script>

<template>
  <Build brand="docker" :svg="DOCKER_SVG" :parts="[{ name: 'Docker', sub: copied ? t().copied : t().copyCommand, onClick: copy }]" :hint="`${t().dockerHint} ${RUN}`" :note="copied" />
</template>
