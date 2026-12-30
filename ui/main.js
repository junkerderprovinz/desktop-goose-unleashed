import { createApp, h, nextTick, shallowRef } from 'vue';
import Menu from './Menu.vue';
import Panel from './Panel.vue';
import Picker from './Picker.vue';

export { picksWord } from './enter.js';

// Draws into an element of the page. show() takes fresh props each time, or null to put it away,
// and resolves once the element has its new size. `always` are props that stay as they are.
const mounting = (component) => (el, onAct, always) => {
  const shown = shallowRef(null);
  const app = createApp(() => shown.value && h(component, { ...always, ...shown.value, onAct }));
  app.mount(el);
  return {
    show(props) {
      shown.value = props;
      el.hidden = !props;
      return nextTick();
    },
    unmount: () => app.unmount(),
  };
};

export const mountPanel = mounting(Panel);
export const mountPicker = mounting(Picker);
export const mountMenu = mounting(Menu);
