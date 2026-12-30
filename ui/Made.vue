<script setup>
// made = { file, url }, where the history keeps no url
defineProps({ made: { type: Object, required: true } });
</script>

<template>
  <figure class="made">
    <img v-if="made.url" :src="made.url" :alt="made.file" />
    <figcaption>{{ made.file }}</figcaption>
  </figure>
</template>
