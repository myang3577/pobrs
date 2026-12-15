// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  AddImplicitRequest,
  AffixQuery,
  AffixSlotPatch,
  ApplyAffixRequest,
  ComparedItem,
  CorruptItemRequest,
  ImplicitSourceId,
  IpcClient,
  ItemCraftPatch,
  VariantSlot,
} from "./types";
import type { EditCommand, Invoke } from "./ipc-commands";
import { parseItemCard, parseItemComparisons } from "./validate/item-craft/item-queries";
import {
  parseItemCorruptOptions,
  parseItemEnchantments,
  parseItemImplicitOptions,
} from "./validate/item-craft/mod-dialogs";
import { parseAffixPreviews } from "./validate/items";
import { parseCrucibleNodes } from "./validate/affixes/crucible";
import { parseItemAffixPool } from "./validate/affixes";

type ItemCommands = Pick<
  IpcClient,
  | "addItem"
  | "addItemImplicit"
  | "applyItemAffix"
  | "availableItemAffixes"
  | "closeDisplayItem"
  | "corruptItem"
  | "corruptItemPreview"
  | "corruptModPreviews"
  | "crucibleModPreviews"
  | "crucibleNodes"
  | "cruciblePreview"
  | "deleteItem"
  | "deleteItems"
  | "enchantItem"
  | "enchantItemPreviews"
  | "equipCustomItem"
  | "equipPoolItem"
  | "compareItem"
  | "implicitModPreviews"
  | "itemAffixPreviews"
  | "itemCard"
  | "itemCorruptOptions"
  | "itemEnchantments"
  | "itemImplicitOptions"
  | "migratedItemText"
  | "moveItem"
  | "openBuildItem"
  | "openItemText"
  | "saveDisplayItem"
  | "setCharacterRune"
  | "setDisplayItemText"
  | "setItemAffixSlot"
  | "setItemModRange"
  | "setItemRune"
  | "setItemVariant"
  | "setItemVariantSlot"
  | "sortItemList"
  | "toggleFlask"
  | "toggleItemModLine"
  | "unequipSlot"
  | "updateItemCraft"
>;

function parseItemText(value: unknown, command: string): string {
  if (typeof value !== "string") {
    throw new TypeError(`${command}: expected item text`);
  }
  return value;
}

function createModDialogCommands(
  invoke: Invoke,
  edit: EditCommand,
): Pick<
  IpcClient,
  | "addItemImplicit"
  | "corruptItem"
  | "corruptItemPreview"
  | "corruptModPreviews"
  | "enchantItem"
  | "enchantItemPreviews"
  | "implicitModPreviews"
  | "itemCorruptOptions"
  | "itemEnchantments"
  | "itemImplicitOptions"
> {
  return {
    addItemImplicit: async (itemId: number, request: AddImplicitRequest) =>
      edit("add_item_implicit", { itemId, request }),
    corruptItem: async (itemId: number, request: CorruptItemRequest) =>
      edit("corrupt_item", { itemId, request }),
    corruptItemPreview: async (itemId: number, request: CorruptItemRequest) =>
      parseItemText(
        await invoke("corrupt_item_preview", { itemId, request }),
        "corrupt_item_preview",
      ),
    corruptModPreviews: async (itemId: number, source: string, affixIds: readonly string[]) =>
      parseAffixPreviews(
        await invoke("corrupt_mod_previews", { affixIds, itemId, source }),
        "corrupt_mod_previews",
      ),
    enchantItem: async (itemId: number, slot: number, line: string | null) =>
      edit("enchant_item", { itemId, line, slot }),
    enchantItemPreviews: async (itemId: number, slot: number, lines: readonly string[]) =>
      parseAffixPreviews(
        await invoke("enchant_item_previews", { itemId, lines, slot }),
        "enchant_item_previews",
      ),
    implicitModPreviews: async (
      itemId: number,
      source: ImplicitSourceId,
      modIds: readonly string[],
    ) =>
      parseAffixPreviews(
        await invoke("implicit_mod_previews", { itemId, modIds, source }),
        "implicit_mod_previews",
      ),
    itemCorruptOptions: async (itemId: number) =>
      parseItemCorruptOptions(
        await invoke("item_corrupt_options", { itemId }),
        "item_corrupt_options",
      ),
    itemEnchantments: async (itemId: number) =>
      parseItemEnchantments(await invoke("item_enchantments", { itemId }), "item_enchantments"),
    itemImplicitOptions: async (itemId: number) =>
      parseItemImplicitOptions(
        await invoke("item_implicit_options", { itemId }),
        "item_implicit_options",
      ),
  };
}

function createItemCommands(invoke: Invoke, edit: EditCommand): ItemCommands {
  return {
    ...createModDialogCommands(invoke, edit),
    addItem: async (rawText: string) => edit("add_item", { rawText }),
    applyItemAffix: async (itemId: number, request: ApplyAffixRequest) =>
      edit("apply_item_affix", { itemId, request }),
    availableItemAffixes: async (itemId: number, query: AffixQuery = {}) =>
      parseItemAffixPool(
        await invoke("available_item_affixes", { itemId, query }),
        "available_item_affixes",
      ),
    closeDisplayItem: async () => edit("close_display_item", {}),
    compareItem: async (item: ComparedItem, slot: string | null) =>
      parseItemComparisons(await invoke("compare_item", { item, slot }), "compare_item"),
    crucibleModPreviews: async (itemId: number, modIds: readonly string[]) =>
      parseAffixPreviews(
        await invoke("crucible_mod_previews", { itemId, modIds }),
        "crucible_mod_previews",
      ),
    crucibleNodes: async (itemId: number) =>
      parseCrucibleNodes(await invoke("crucible_nodes", { itemId })),
    cruciblePreview: async (itemId, selections) =>
      parseItemText(await invoke("crucible_preview", { itemId, selections }), "crucible_preview"),
    deleteItem: async (itemId: number) => edit("delete_item", { itemId }),
    deleteItems: async (itemIds: readonly number[]) => edit("delete_items", { itemIds }),
    equipCustomItem: async (slot: string, rawText: string) =>
      edit("equip_custom_item", { rawText, slot }),
    equipPoolItem: async (itemId: number, slot: string) =>
      edit("equip_pool_item", { itemId, slot }),
    itemAffixPreviews: async (itemId: number, affixIds: readonly string[]) =>
      parseAffixPreviews(
        await invoke("item_affix_previews", { affixIds, itemId }),
        "item_affix_previews",
      ),
    itemCard: async (rawText: string) =>
      parseItemCard(await invoke("item_card", { rawText }), "item_card"),
    migratedItemText: async (rawText: string) =>
      parseItemText(await invoke("migrated_item_text", { rawText }), "migrated_item_text"),
    moveItem: async (itemId: number, beforeId: number | null) =>
      edit("move_item", { beforeId, itemId }),
    openBuildItem: async (itemId: number) => edit("open_build_item", { itemId }),
    openItemText: async (rawText: string) => edit("open_item_text", { rawText }),
    saveDisplayItem: async () => edit("save_display_item", {}),
    setCharacterRune: async (slot: string, runeName: string | null) =>
      edit("set_character_rune", { runeName, slot }),
    setDisplayItemText: async (rawText: string) => edit("set_display_item_text", { rawText }),
    setItemAffixSlot: async (itemId: number, patch: AffixSlotPatch) =>
      edit("set_item_affix_slot", { itemId, patch }),
    setItemModRange: async (itemId: number, lineId: number, value: number) =>
      edit("set_item_mod_range", { itemId, lineId, value }),
    setItemRune: async (itemId: number, socketIndex: number, runeName: string | null) =>
      edit("set_item_rune", { itemId, runeName, socketIndex }),
    setItemVariant: async (itemId: number, variant: number) =>
      edit("set_item_variant", { itemId, variant }),
    setItemVariantSlot: async (itemId: number, slot: VariantSlot, variantId: number) =>
      edit("set_item_variant_slot", { itemId, slot, variantId }),
    sortItemList: async () => edit("sort_item_list", {}),
    toggleFlask: async (slot: string) => edit("toggle_flask", { slot }),
    toggleItemModLine: async (itemId: number, line: number) =>
      edit("toggle_item_mod_line", { itemId, line }),
    unequipSlot: async (slot: string) => edit("unequip_slot", { slot }),
    updateItemCraft: async (itemId: number, patch: ItemCraftPatch) =>
      edit("update_item_craft", { itemId, patch }),
  };
}

export { createItemCommands };
