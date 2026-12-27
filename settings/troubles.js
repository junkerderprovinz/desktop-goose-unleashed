import { shallowRef } from 'vue';

// What could not be read the last time around, as { id, problem, params } with the id of the connection.
export const troubles = shallowRef([]);

const tauri = window.__TAURI__;
const tell = (found) => (troubles.value = found);
if (tauri) {
  tauri.event.listen('troubles', ({ payload }) => tell(payload));
  tauri.core.invoke('troubles').then(tell);
}
