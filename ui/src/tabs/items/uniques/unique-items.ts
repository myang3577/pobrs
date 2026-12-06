import type { UniqueItemOption } from "../../../backend/types";

/** All item types of the uniques, sorted and without duplicates. */
function uniqueTypesOf(uniques: readonly UniqueItemOption[]): readonly string[] {
  return [...new Set(uniques.map((unique) => unique.item_type))].toSorted();
}

/** The uniques whose name, base, type, or text contains the query, in an item type if given. */
function filterUniques(
  uniques: readonly UniqueItemOption[],
  query: string,
  itemType: string,
): readonly UniqueItemOption[] {
  const needle = query.trim().toLowerCase();
  return uniques.filter(
    (unique) =>
      (itemType === "" || unique.item_type === itemType) &&
      (needle === "" ||
        unique.name.toLowerCase().includes(needle) ||
        unique.base_name.toLowerCase().includes(needle) ||
        unique.item_type.toLowerCase().includes(needle) ||
        unique.raw.toLowerCase().includes(needle)),
  );
}

export { filterUniques, uniqueTypesOf };
