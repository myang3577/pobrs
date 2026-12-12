// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  AffixQuery,
  ApplyAffixRequest,
  ClusterJewelCraftSpec,
  ComparedItem,
  IpcClient,
  ItemCraftPatch,
  VariantSlot,
} from "./types";
import type { EditCommand, Invoke } from "./ipc-commands";
import {
  parseClusterJewelAffixPool,
  parseClusterJewelCatalog,
  parseItemAffixPool,
} from "./validate/affixes";
import { parseItemCard, parseItemComparisons } from "./validate/item-craft/item-queries";
import { parseAffixPreviews } from "./validate/items";
import { parseCrucibleNodes } from "./validate/affixes/crucible";
import { parseItemDiffPreview } from "./validate/build-view";

type ItemCommands = Pick<
  IpcClient,
  | "addItem"
  | "applyItemAffix"
  | "availableItemAffixes"
  | "clusterJewelAffixes"
  | "clusterJewelCatalog"
  | "craftClusterJewel"
  | "crucibleNodes"
  | "crucibleModPreviews"
  | "cruciblePreview"
  | "deleteItem"
  | "deleteItems"
  | "duplicatePoolItem"
  | "equipCustomItem"
  | "equipPoolItem"
  | "compareItem"
  | "itemAffixPreviews"
  | "itemCard"
  | "migratedItemText"
  | "moveItem"
  | "previewEquipItem"
  | "previewUpdateItemText"
  | "setCharacterRune"
  | "setItemModRange"
  | "setItemRune"
  | "setItemVariant"
  | "setItemVariantSlot"
  | "toggleFlask"
  | "toggleItemModLine"
  | "unequipSlot"
  | "updateItemById"
  | "updateItemCraft"
  | "updateItemText"
>;

function parseItemText(value: unknown, command: string): string {
  if (typeof value !== "string") {
    throw new TypeError(`${command}: expected item text`);
  }
  return value;
}

function createItemCommands(invoke: Invoke, edit: EditCommand): ItemCommands {
  return {
    addItem: async (rawText: string) => edit("add_item", { rawText }),
    applyItemAffix: async (itemId: number, request: ApplyAffixRequest) =>
      edit("apply_item_affix", { itemId, request }),
    availableItemAffixes: async (itemId: number, query: AffixQuery = {}) =>
      parseItemAffixPool(
        await invoke("available_item_affixes", { itemId, query }),
        "available_item_affixes",
      ),
    clusterJewelAffixes: async (baseName: string, skillId: string) =>
      parseClusterJewelAffixPool(
        await invoke("cluster_jewel_affixes", { baseName, skillId }),
        "cluster_jewel_affixes",
      ),
    clusterJewelCatalog: async () =>
      parseClusterJewelCatalog(await invoke("cluster_jewel_catalog"), "cluster_jewel_catalog"),
    compareItem: async (item: ComparedItem, slot: string | null) =>
      parseItemComparisons(await invoke("compare_item", { item, slot }), "compare_item"),
    craftClusterJewel: async (spec: ClusterJewelCraftSpec) => edit("craft_cluster_jewel", { spec }),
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
    duplicatePoolItem: async (itemId: number) => edit("duplicate_pool_item", { itemId }),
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
    previewEquipItem: async (slot: string, rawText: string) =>
      parseItemDiffPreview(
        await invoke("preview_equip_item", { rawText, slot }),
        "preview_equip_item",
      ),
    previewUpdateItemText: async (slot: string, rawText: string) =>
      parseItemDiffPreview(
        await invoke("preview_update_item_text", { rawText, slot }),
        "preview_update_item_text",
      ),
    setCharacterRune: async (slot: string, runeName: string | null) =>
      edit("set_character_rune", { runeName, slot }),
    setItemModRange: async (itemId: number, lineId: number, value: number) =>
      edit("set_item_mod_range", { itemId, lineId, value }),
    setItemRune: async (itemId: number, socketIndex: number, runeName: string | null) =>
      edit("set_item_rune", { itemId, runeName, socketIndex }),
    setItemVariant: async (itemId: number, variant: number) =>
      edit("set_item_variant", { itemId, variant }),
    setItemVariantSlot: async (itemId: number, slot: VariantSlot, variantId: number) =>
      edit("set_item_variant_slot", { itemId, slot, variantId }),
    toggleFlask: async (slot: string) => edit("toggle_flask", { slot }),
    toggleItemModLine: async (itemId: number, line: number) =>
      edit("toggle_item_mod_line", { itemId, line }),
    unequipSlot: async (slot: string) => edit("unequip_slot", { slot }),
    updateItemById: async (itemId: number, rawText: string) =>
      edit("update_item_by_id", { itemId, rawText }),
    updateItemCraft: async (itemId: number, patch: ItemCraftPatch) =>
      edit("update_item_craft", { itemId, patch }),
    updateItemText: async (slot: string, rawText: string) =>
      edit("update_item_text", { rawText, slot }),
  };
}

export { createItemCommands };
