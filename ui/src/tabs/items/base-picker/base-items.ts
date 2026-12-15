import type { BaseItemOption, ItemCraftPatch } from "../../../backend/types";

/** The bases whose name or item type contains the query, in an item type if one is given. */
function filterBases(
  bases: readonly BaseItemOption[],
  query: string,
  itemType: string,
): readonly BaseItemOption[] {
  const needle = query.trim().toLowerCase();
  return bases.filter(
    (base) =>
      (itemType === "" || base.item_type === itemType) &&
      (needle === "" ||
        base.label.toLowerCase().includes(needle) ||
        base.item_type.toLowerCase().includes(needle)),
  );
}

/** The crafting update that swaps an item to the base. */
function baseSwapPatch(base: BaseItemOption): ItemCraftPatch {
  if (base.base_type_id === null) {
    return { base_name: base.name };
  }
  return { base_name: base.name, base_type_id: base.base_type_id };
}

export { baseSwapPatch, filterBases };
