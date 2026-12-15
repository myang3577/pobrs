// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  AddImplicitRequest,
  AffixSlotPatch,
  ApplyAffixRequest,
  CorruptItemRequest,
  IpcClient,
  ItemCraftPatch,
  VariantSlot,
} from "../../backend/types";
import type { ItemEditRunners } from "./edit-runner";

interface ItemEdits {
  readonly handleAddItem: (rawText: string) => Promise<boolean>;
  readonly handleAddItemImplicit: (itemId: number, request: AddImplicitRequest) => Promise<boolean>;
  readonly handleAddSharedItem: (id: number) => Promise<boolean>;
  readonly handleApplyItemAffix: (itemId: number, request: ApplyAffixRequest) => Promise<boolean>;
  /** Hides the display item without a change to the build. */
  readonly handleCloseDisplayItem: () => Promise<boolean>;
  readonly handleCorruptItem: (itemId: number, request: CorruptItemRequest) => Promise<boolean>;
  readonly handleDeleteItem: (itemId: number) => Promise<boolean>;
  /** Deletes `itemIds` sequentially in one queued batch, stopping on failure or build replace. */
  readonly handleDeleteItems: (itemIds: readonly number[]) => Promise<boolean>;
  readonly handleEnchantItem: (
    itemId: number,
    slot: number,
    line: string | null,
  ) => Promise<boolean>;
  readonly handleEquipCustomItem: (slot: string, rawText: string) => Promise<boolean>;
  readonly handleEquipPoolItem: (itemId: number, slot: string) => Promise<boolean>;
  /** Sorts the build's item list by primary slot, equipped status, and item name. */
  readonly handleSortItemList: () => Promise<boolean>;
  /** Item text with what it takes from the equipped item of its slot. */
  readonly handleMigrateItemText: (rawText: string) => Promise<string>;
  /** Moves an item before item `beforeId` in the item list. */
  readonly handleMoveItem: (itemId: number, beforeId: number) => Promise<boolean>;
  /** Shows a copy of build item `itemId` as the display item. */
  readonly handleOpenBuildItem: (itemId: number) => Promise<boolean>;
  /** Shows the new item `rawText` as the display item. */
  readonly handleOpenItemText: (rawText: string) => Promise<boolean>;
  /** Writes the display item to the build and hides it. */
  readonly handleSaveDisplayItem: () => Promise<boolean>;
  readonly handleSetCharacterRune: (slot: string, runeName: string | null) => Promise<boolean>;
  /** Replaces the text of the display item. */
  readonly handleSetDisplayItemText: (rawText: string) => Promise<boolean>;
  readonly handleSetItemAffixSlot: (itemId: number, patch: AffixSlotPatch) => Promise<boolean>;
  readonly handleSetItemModRange: (
    itemId: number,
    lineId: number,
    value: number,
  ) => Promise<boolean>;
  readonly handleSetItemRune: (
    itemId: number,
    socketIndex: number,
    runeName: string | null,
  ) => Promise<boolean>;
  readonly handleSetItemVariant: (itemId: number, variant: number) => Promise<boolean>;
  readonly handleSetItemVariantSlot: (
    itemId: number,
    slot: VariantSlot,
    variantId: number,
  ) => Promise<boolean>;
  readonly handleToggleFlask: (slot: string) => Promise<boolean>;
  readonly handleToggleItemModLine: (itemId: number, line: number) => Promise<boolean>;
  readonly handleUnequipSlot: (slot: string) => Promise<boolean>;
  readonly handleUpdateItemCraft: (itemId: number, patch: ItemCraftPatch) => Promise<boolean>;
}

/** Item equip, pool, preview, variant, roll, rune, and crafting edit handlers. */
function createItemEdits(client: IpcClient, runners: ItemEditRunners): ItemEdits {
  const { edit, editBatch } = runners;
  return {
    handleAddItem: async (rawText) => edit(async () => client.addItem(rawText)),
    handleAddItemImplicit: async (itemId, request) =>
      edit(async () => client.addItemImplicit(itemId, request)),
    handleAddSharedItem: async (id) => edit(async () => client.addSharedItem(id)),
    handleApplyItemAffix: async (itemId, request) =>
      edit(async () => client.applyItemAffix(itemId, request)),
    handleCloseDisplayItem: async () => edit(async () => client.closeDisplayItem()),
    handleCorruptItem: async (itemId, request) =>
      edit(async () => client.corruptItem(itemId, request)),
    handleDeleteItem: async (itemId) => edit(async () => client.deleteItem(itemId)),
    handleDeleteItems: async (itemIds) =>
      // A batch does not run after another build replaced the build of the IDs.
      editBatch(async (apply) => {
        apply(await client.deleteItems(itemIds));
        return true;
      }),
    handleEnchantItem: async (itemId, slot, line) =>
      edit(async () => client.enchantItem(itemId, slot, line)),
    handleEquipCustomItem: async (slot, rawText) =>
      edit(async () => client.equipCustomItem(slot, rawText)),
    handleEquipPoolItem: async (itemId, slot) =>
      edit(async () => client.equipPoolItem(itemId, slot)),
    handleMigrateItemText: async (rawText) => client.migratedItemText(rawText),
    handleMoveItem: async (itemId, beforeId) => edit(async () => client.moveItem(itemId, beforeId)),
    handleOpenBuildItem: async (itemId) => edit(async () => client.openBuildItem(itemId)),
    handleOpenItemText: async (rawText) => edit(async () => client.openItemText(rawText)),
    handleSaveDisplayItem: async () => edit(async () => client.saveDisplayItem()),
    handleSetCharacterRune: async (slot, runeName) =>
      edit(async () => client.setCharacterRune(slot, runeName)),
    handleSetDisplayItemText: async (rawText) =>
      edit(async () => client.setDisplayItemText(rawText)),
    handleSetItemAffixSlot: async (itemId, patch) =>
      edit(async () => client.setItemAffixSlot(itemId, patch)),
    handleSetItemModRange: async (itemId, lineId, value) =>
      edit(async () => client.setItemModRange(itemId, lineId, value)),
    handleSetItemRune: async (itemId, socketIndex, runeName) =>
      edit(async () => client.setItemRune(itemId, socketIndex, runeName)),
    handleSetItemVariant: async (itemId, variant) =>
      edit(async () => client.setItemVariant(itemId, variant)),
    handleSetItemVariantSlot: async (itemId, slot, variantId) =>
      edit(async () => client.setItemVariantSlot(itemId, slot, variantId)),
    handleSortItemList: async () => edit(async () => client.sortItemList()),
    handleToggleFlask: async (slot) => edit(async () => client.toggleFlask(slot)),
    handleToggleItemModLine: async (itemId, line) =>
      edit(async () => client.toggleItemModLine(itemId, line)),
    handleUnequipSlot: async (slot) => edit(async () => client.unequipSlot(slot)),
    handleUpdateItemCraft: async (itemId, patch) =>
      edit(async () => client.updateItemCraft(itemId, patch)),
  };
}

export { createItemEdits };
export type { ItemEdits };
