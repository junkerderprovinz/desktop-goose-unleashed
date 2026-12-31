/** Makes a field as tall as its text where the style sheet cannot, as in WebKit before Safari 26.2. */
function grow(el) {
  if (CSS.supports('field-sizing', 'content')) return;
  el.style.height = 'auto';
  el.style.height = `${el.scrollHeight + el.offsetHeight - el.clientHeight}px`;
}

export const vGrow = { mounted: grow, updated: grow };
