import { ref, shallowRef, watch } from 'vue';

// Looks through the directory while somebody types.
export function useDirectory(search) {
  const query = ref('');
  const result = shallowRef({ hits: [] });
  watch(query, (typed, _, onCleanup) => {
    const wanted = typed.trim();
    if (!search || wanted.length < 2) {
      result.value = { hits: [] };
      return;
    }
    result.value = { ...result.value, busy: true };
    let gone = false;
    const later = setTimeout(async () => {
      const next = await search(wanted).then((hits) => ({ hits }), (error) => ({ hits: [], error }));
      if (!gone) result.value = { ...next, query: typed };
    }, 400);
    onCleanup(() => {
      gone = true;
      clearTimeout(later);
    });
  });
  return { query, result };
}
