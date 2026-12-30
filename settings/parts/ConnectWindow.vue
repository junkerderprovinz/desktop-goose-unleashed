<script setup>
import { computed, ref, shallowRef } from 'vue';
import { Button, FieldRow, FieldRowGroup, Notice, PasswordField, PickerWindow, TextField } from '@glimstone/vue';
import { isMissing, isOptional, isSecret, withEmail } from '../connection.js';
import { useDirectory } from '../directory.js';
import { found, kindOf, labelOf, sorry, starterOf } from '../kinds.js';
import { fill, t, theirs } from '../text.js';
import Manners from './Manners.vue';
import ModelField from './ModelField.vue';

const props = defineProps({
  kinds: { type: Object, required: true },
  wording: { type: Object, required: true },
  edited: { type: Object, default: undefined },
  save: { type: Function, required: true },
});
const emit = defineEmits(['close']);

const kind = shallowRef(props.edited && kindOf(props.kinds, props.edited));
const form = shallowRef({ ...kind.value?.fields, ...props.edited });
// What is being edited, until another kind takes its place.
const kept = shallowRef(props.edited);
// A half-typed address may belong to somebody else, who must not get the key.
const address = ref(form.value.address);
const trouble = ref('');
const busy = ref(false);
const { query, result: directory } = useDirectory(props.kinds.search);

const label = computed(() => labelOf(kind.value, props.wording));
const starter = computed(() => starterOf(kind.value, form.value.command));

function pick(id) {
  const hit = directory.value.hits.find((h) => h.id === id);
  const next = hit ? found(hit) : props.kinds.items.find((i) => i.id === id);
  const own = hit && { title: next.label, asks: hit.asks, env: Object.fromEntries(hit.asks.filter((a) => !a.secret).map((a) => [a.name, a.value])) };
  kind.value = next;
  kept.value = !hit && props.edited?.client === id ? props.edited : undefined;
  form.value = { name: '', ...next.fields, ...own, ...kept.value };
  address.value = form.value.address;
}

function put(name, value) {
  form.value = name === 'email' ? withEmail(form.value, value) : { ...form.value, [name]: value };
}
const answer = (part, name, value) => put(part, { ...form.value[part], [name]: value });

// An optional key may never have been given.
const keptNote = (name, needed) => (kept.value && (needed || form.value.sealed?.includes(name)) ? t().keyKept : undefined);
const canDrop = (name, needed) => !needed && form.value.sealed?.includes(name);
const drop = (name) => put('sealed', form.value.sealed.filter((other) => other !== name));

// The window waits for the key to be kept, so it closes only after that.
function store() {
  trouble.value = '';
  busy.value = true;
  props
    .save({ ...form.value, client: kind.value.id }, kept.value?.id)
    .then(
      () => emit('close'),
      (e) => (trouble.value = sorry(e, label.value)),
    )
    .finally(() => (busy.value = false));
  return false;
}

const items = computed(() => [
  ...props.kinds.items.map((item) => ({ ...item, label: labelOf(item, props.wording), tip: props.wording.kinds?.[item.id]?.[1] })),
  ...directory.value.hits.map((hit) => ({
    id: hit.id,
    label: hit.title,
    tip: `${hit.description} (${hit.id.split('/')[0]})`,
    mark: found(hit).mark,
    group: hit.best ? 'best' : 'found',
    terms: [directory.value.query, hit.id],
  })),
]);
const groups = props.kinds.groups.map((id) => ({ id, title: props.wording.groups[id], hint: id === 'found' ? props.wording.stranger : undefined }));
const text = computed(() => {
  if (!props.kinds.search) return t().window;
  const { error, busy } = directory.value;
  return { ...t().window, search: props.wording.search, none: error ? sorry(error) : busy ? props.wording.looking : t().window.none };
});
const actions = computed(() => [
  {
    label: props.edited ? t().save : t().add,
    labelKey: props.edited ? 'Check' : 'Add',
    primary: true,
    busy: busy.value,
    disabled: busy.value || (Boolean(kind.value) && isMissing(kind.value, form.value, kept.value)),
    onClick: store,
  },
]);

// The picker keeps its search to itself, but its events pass by here. The button and
// the key that clear the field change it only after their event.
function follow(e) {
  const field = e.currentTarget.querySelector('[type=search]');
  if (field) setTimeout(() => (query.value = field.value));
}
</script>

<template>
  <PickerWindow
    :title="wording.title"
    :hint="wording.hint"
    :items="items"
    :groups="groups"
    :search="Boolean(kinds.search)"
    :text="text"
    :selected="kind?.id"
    :actions="actions"
    @pick="pick"
    @back="kind = undefined"
    @close="emit('close')"
    @input="follow"
    @click="follow"
    @keyup="follow"
  >
    <template v-if="kind" #default>
      <div class="form" @change="address = form.address">
        <FieldRowGroup>
          <FieldRow :label="t().name">
            <TextField :model-value="form.name" :placeholder="label" maxlength="40" @update:model-value="put('name', $event)" />
          </FieldRow>
          <FieldRow v-for="name in Object.keys(kind.fields)" :key="name" :label="t().fields[name][0]" :hint="t().fields[name][1]">
            <PasswordField
              v-if="isSecret(name)"
              :model-value="form[name]"
              :placeholder="keptNote(name, !isOptional(kind, name))"
              autocomplete="off"
              :text="theirs().passwordField"
              @update:model-value="put(name, $event)"
            />
            <ModelField
              v-else-if="name === 'model'"
              :model-value="form.model"
              :item="{ ...form, address, client: kind.id }"
              :name="label"
              :list="kinds.models"
              :needed="!isOptional(kind, name)"
              @update:model-value="put(name, $event)"
            />
            <TextField v-else mono :model-value="form[name]" @update:model-value="put(name, $event)" />
            <Button v-if="canDrop(name, !isOptional(kind, name))" :label="t().remove" :label-key="null" @click="drop(name)" />
          </FieldRow>
          <FieldRow v-for="{ name, hint, secret, required } in form.asks" :key="name" :label="name" :hint="hint">
            <PasswordField
              v-if="secret"
              :model-value="form.secrets?.[name]"
              :placeholder="keptNote(name, required)"
              autocomplete="off"
              :text="theirs().passwordField"
              @update:model-value="answer('secrets', name, $event)"
            />
            <TextField v-else mono :model-value="form.env[name]" @update:model-value="answer('env', name, $event)" />
            <Button v-if="canDrop(name, required)" :label="t().remove" :label-key="null" @click="drop(name)" />
          </FieldRow>
        </FieldRowGroup>
        <Notice v-if="'link' in kind.fields || kind.group === 'ready'">{{ wording.kinds[kind.id][1] }}</Notice>
        <Notice v-if="kind.id === 'found'" tone="warn">{{ wording.stranger }}</Notice>
        <Notice v-if="starter">{{ fill(t().toolWindow.needs, { name: starter }) }}</Notice>
        <Manners :kind="kind.id" :name="label" />
        <Notice v-if="trouble" tone="fail">{{ trouble }}</Notice>
      </div>
    </template>
  </PickerWindow>
</template>
