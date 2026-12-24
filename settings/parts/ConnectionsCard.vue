<script setup>
import { computed, h, shallowRef } from 'vue';
import { Button, Card, EmptyState } from '@glimstone/vue';
import { agent } from '../../src/agent.js';
import { seal, secretId } from '../connection.js';
import { kindOf } from '../kinds.js';
import { state } from '../state.js';
import { t } from '../text.js';
import ConnectWindow from './ConnectWindow.vue';
import ConnectionItem from './ConnectionItem.vue';

const props = defineProps({
  title: { type: String, required: true },
  hint: { type: String, default: undefined },
  kinds: { type: Object, required: true },
  wording: { type: Object, required: true },
  empty: { type: String, required: true },
  art: { type: String, required: true },
  list: { type: Array, required: true },
  active: { type: Number, default: undefined },
  test: { type: Function, required: true },
  use: { type: Function, default: undefined },
});
const emit = defineEmits(['change']);

const scenes = new URL('../scenes/', import.meta.url).href;
const scene = computed(() => {
  const src = `${scenes}${state.value.helper ?? 'goose'}-${props.art}.webp`;
  return () => h('img', { class: 'scene', src, alt: '' });
});

const open = shallowRef(null);

async function save(given) {
  const { edited } = open.value;
  const { item, safe } = seal(edited?.id ?? Date.now(), given);
  for (const [id, value] of safe) await agent.keep(id, value);
  emit('change', edited ? props.list.map((x) => (x.id === item.id ? item : x)) : [...props.list, item]);
}

function remove({ id, asks = [] }) {
  const kept = [id, ...asks.filter((a) => a.secret).map((a) => secretId(id, a.name))];
  kept.forEach((k) => agent.keep(k, '').catch(() => {}));
  emit('change', props.list.filter((x) => x.id !== id));
}
</script>

<template>
  <Card :title="title" :hint="hint">
    <template v-if="list.length === 0">
      <EmptyState nested :glyph="scene" :title="empty" />
      <div class="glim-empty-foot"><Button :label="t().add" label-key="Add" @click="open = {}" /></div>
    </template>
    <template v-else>
      <div class="connections">
        <ConnectionItem
          v-for="item in list"
          :key="item.id"
          :item="item"
          :kind="kindOf(kinds, item)"
          :wording="wording"
          :active="item.id === active"
          :test="test"
          :use="use && (() => use(item.id))"
          @edit="open = { edited: item }"
          @remove="remove(item)"
        />
      </div>
      <div class="foot"><Button :label="t().add" label-key="Add" @click="open = {}" /></div>
    </template>
    <ConnectWindow v-if="open" :kinds="kinds" :wording="wording" :edited="open.edited" :save="save" @close="open = null" />
  </Card>
</template>
