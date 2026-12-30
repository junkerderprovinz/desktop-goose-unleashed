/** While a word of Japanese or Chinese is being picked, the keys belong to it. WebKit only tells by the 229. */
export const picksWord = (e) => e.isComposing || e.keyCode === 229;

export function sendOnEnter(e) {
  if (e.shiftKey || picksWord(e)) return;
  e.preventDefault();
  e.target.form.requestSubmit();
}
