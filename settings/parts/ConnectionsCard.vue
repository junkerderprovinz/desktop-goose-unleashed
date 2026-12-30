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
  empty: { type: String, default: undefined },
  art: { type: String, required: true },
  list: { type: Array, required: true },
  active: { type: Number, default: undefined },
  test: { type: Function, required: true },
  use: { type: Function, default: undefined },
  // Whether there is room for one only.
  single: Boolean,
});
const emit = defineEmits(['change']);

const scenes = new URL('../scenes/', import.meta.url).href;
const scene = computed(() => {
  const src = `${scenes}${state.value.helper ?? 'goose'}-${props.art}.webp`;
  return () => h('img', { class: 'scene', src, alt: '' });
});

const bare = computed(() => Boolean(props.empty) && props.list.length === 0);

const open = shallowRef(null);

function forget({ id, asks = [] }) {
  const kept = [id, ...asks.filter((a) => a.secret).map((a) => secretId(id, a.name))];
  kept.forEach((k) => agent.keep(k, '').catch(() => {}));
}

// Another kind in place of the edited one comes without an id, so it never gets at the old key.
async function save(given, id = Date.now()) {
  const { edited } = open.value;
  const { item, safe } = seal(id, given, edited?.id === id ? edited.sealed : []);
  for (const [place, value] of safe) await agent.keep(place, value);
  emit('change', edited ? props.list.map((x) => (x.id === edited.id ? item : x)) : [...props.list, item]);
  if (edited && edited.id !== id) forget(edited);
}

function remove(item) {
  forget(item);
  emit('change', props.list.filter((x) => x.id !== item.id));
}
</script>

<template>
  <Card :title="title" :hint="hint">
    <div v-if="$slots.default || list.length" class="connections">
      <slot />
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
    <EmptyState v-if="bare" nested :glyph="scene" :title="empty" />
    <div v-if="!single || bare" :class="bare ? 'glim-empty-foot' : 'foot'"><Button :label="t().add" label-key="Add" @click="open = {}" /></div>
    <ConnectWindow v-if="open" :kinds="kinds" :wording="wording" :edited="open.edited" :save="save" @close="open = null" />
  </Card>
</template>
