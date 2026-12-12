// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

/** Pairs each item with a unique key from `name`. A repeated name gets a counter suffix. */
function withKeys<Item>(
  items: readonly Item[],
  name: (item: Item) => string,
): { key: string; item: Item }[] {
  const seen = new Map<string, number>();
  return items.map((item) => {
    const base = name(item);
    const count = (seen.get(base) ?? 0) + 1;
    seen.set(base, count);
    return { item, key: `${base}#${count}` };
  });
}

export { withKeys };
