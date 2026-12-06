// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  ApplyAffixRequest,
  BuildView,
  ClusterJewelCraftSpec,
  IpcClient,
  ItemCraftPatch,
  ItemDiffPreview,
  VariantSlot,
} from "../backend/types";

type EditFn = (action: () => Promise<BuildView>) => Promise<boolean>;
type EditWithErrorFn = (action: () => Promise<BuildView>) => Promise<string | undefined>;

interface ItemEdits {
  readonly handleAddItem: (rawText: string) => Promise<boolean>;
  readonly handleApplyItemAffix: (itemId: number, request: ApplyAffixRequest) => Promise<boolean>;
  readonly handleCraftClusterJewel: (spec: ClusterJewelCraftSpec) => Promise<string | undefined>;
  readonly handleDeleteItem: (itemId: number) => Promise<boolean>;
  readonly handleDuplicatePoolItem: (itemId: number) => Promise<boolean>;
  readonly handleEquipCustomItem: (slot: string, rawText: string) => Promise<boolean>;
  readonly handleEquipPoolItem: (itemId: number, slot: string) => Promise<boolean>;
  readonly handlePreviewEquipItem: (slot: string, rawText: string) => Promise<ItemDiffPreview>;
  readonly handlePreviewUpdateItemText: (slot: string, rawText: string) => Promise<ItemDiffPreview>;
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
  readonly handleUnequipSlot: (slot: string) => Promise<boolean>;
  readonly handleUpdateItemById: (itemId: number, rawText: string) => Promise<boolean>;
  readonly handleUpdateItemCraft: (itemId: number, patch: ItemCraftPatch) => Promise<boolean>;
  readonly handleUpdateItemText: (slot: string, rawText: string) => Promise<boolean>;
}

/** Item equip, pool, preview, variant, roll, rune, and crafting edit handlers. */
function createItemEdits(
  client: IpcClient,
  edit: EditFn,
  editWithError: EditWithErrorFn,
): ItemEdits {
  return {
    handleAddItem: async (rawText) => edit(async () => client.addItem(rawText)),
    handleApplyItemAffix: async (itemId, request) =>
      edit(async () => client.applyItemAffix(itemId, request)),
    handleCraftClusterJewel: async (spec) =>
      editWithError(async () => client.craftClusterJewel(spec)),
    handleDeleteItem: async (itemId) => edit(async () => client.deleteItem(itemId)),
    handleDuplicatePoolItem: async (itemId) => edit(async () => client.duplicatePoolItem(itemId)),
    handleEquipCustomItem: async (slot, rawText) =>
      edit(async () => client.equipCustomItem(slot, rawText)),
    handleEquipPoolItem: async (itemId, slot) =>
      edit(async () => client.equipPoolItem(itemId, slot)),
    handlePreviewEquipItem: async (slot, rawText) => client.previewEquipItem(slot, rawText),
    handlePreviewUpdateItemText: async (slot, rawText) =>
      client.previewUpdateItemText(slot, rawText),
    handleSetItemModRange: async (itemId, lineId, value) =>
      edit(async () => client.setItemModRange(itemId, lineId, value)),
    handleSetItemRune: async (itemId, socketIndex, runeName) =>
      edit(async () => client.setItemRune(itemId, socketIndex, runeName)),
    handleSetItemVariant: async (itemId, variant) =>
      edit(async () => client.setItemVariant(itemId, variant)),
    handleSetItemVariantSlot: async (itemId, slot, variantId) =>
      edit(async () => client.setItemVariantSlot(itemId, slot, variantId)),
    handleToggleFlask: async (slot) => edit(async () => client.toggleFlask(slot)),
    handleUnequipSlot: async (slot) => edit(async () => client.unequipSlot(slot)),
    handleUpdateItemById: async (itemId, rawText) =>
      edit(async () => client.updateItemById(itemId, rawText)),
    handleUpdateItemCraft: async (itemId, patch) =>
      edit(async () => client.updateItemCraft(itemId, patch)),
    handleUpdateItemText: async (slot, rawText) =>
      edit(async () => client.updateItemText(slot, rawText)),
  };
}

export { createItemEdits };
export type { ItemEdits };
