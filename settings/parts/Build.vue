<script setup>
import { BrandMark, ReadmeButton } from '@glimstone/vue';
import { t } from '../text.js';
import { desktop, openUrl } from '../updates.js';

defineProps({ brand: { type: String, required: true }, svg: { type: String, required: true } });

// A link in the desktop app would replace the settings with the page it leads to.
function follow(e) {
  if (!desktop) return;
  e.preventDefault();
  openUrl(e.currentTarget.href);
}
</script>

<template>
  <ReadmeButton :brand="brand" :mark-class="`glim-${brand}-mark`" :soon-label="t().soon" @link-click="follow">
    <template #mark><BrandMark :svg="svg" /></template>
  </ReadmeButton>
</template>
