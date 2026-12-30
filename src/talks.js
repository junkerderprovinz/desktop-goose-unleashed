/** What tells a talk from the others. Older versions gave them no number, and there every task is one. */
export const numberOf = ({ talk, at }) => talk ?? at;

/** The talks of a history with all their rounds, first the one that went on last. Each letter stands alone. */
export function talks(history) {
  const found = new Map();
  for (const exchange of [...history].reverse()) {
    const key = exchange.from ? exchange : numberOf(exchange);
    if (!found.has(key)) found.set(key, []);
    found.get(key).unshift(exchange);
  }
  return [...found.values()];
}
