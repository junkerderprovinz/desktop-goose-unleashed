export function sendOnEnter(e) {
  // While a word of Japanese or Chinese is being picked, Enter belongs to it. WebKit only tells by the 229.
  if (e.shiftKey || e.isComposing || e.keyCode === 229) return;
  e.preventDefault();
  e.target.form.requestSubmit();
}
