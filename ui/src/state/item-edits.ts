// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  ApplyAffixRequest,
  BuildView,
  ClusterJewelCraftSpec,
  ExportedBuild,
  IpcClient,
  ItemCraftPatch,
  ItemDiffPreview,
  VariantSlot,
} from "../backend/types";
import { useCallback, useEffect, useRef } from "react";
import type { CardLineRef } from "../backend/types/commands";

type EditFn = (action: () => Promise<BuildView>) => Promise<boolean>;
type RunBatchFn = (
  action: (apply: (next: BuildView) => void) => Promise<boolean>,
) => Promise<boolean>;
type EditWithErrorFn = (action: () => Promise<BuildView>) => Promise<string | undefined>;

interface ItemEditRunners {
  readonly edit: EditFn;
  readonly editBatch: RunBatchFn;
  readonly editWithError: EditWithErrorFn;
}

interface ExportEntry {
  /** The build that was exported. A later build object means the export is stale. */
  readonly build: BuildView | undefined;
  readonly exported: ExportedBuild;
}

/** The export of `build`. `undefined` when the build changed since the export. */
function currentExport(
  entry: ExportEntry | undefined,
  build: BuildView | undefined,
): ExportedBuild | undefined {
  if (entry?.build === build) {
    return entry?.exported;
  }
  return undefined;
}

interface ItemEdits {
  readonly handleAddItem: (rawText: string) => Promise<boolean>;
  readonly handleAddSharedItem: (id: number) => Promise<boolean>;
  readonly handleApplyItemAffix: (itemId: number, request: ApplyAffixRequest) => Promise<boolean>;
  readonly handleCraftClusterJewel: (spec: ClusterJewelCraftSpec) => Promise<string | undefined>;
  readonly handleDeleteItem: (itemId: number) => Promise<boolean>;
  /** Deletes `itemIds` sequentially in one queued batch, stopping on failure or build replace. */
  readonly handleDeleteItems: (itemIds: readonly number[]) => Promise<boolean>;
  readonly handleDuplicatePoolItem: (itemId: number) => Promise<boolean>;
  readonly handleEquipCustomItem: (slot: string, rawText: string) => Promise<boolean>;
  readonly handleEquipPoolItem: (itemId: number, slot: string) => Promise<boolean>;
  /** Item text with what it takes from the equipped item of its slot. */
  readonly handleMigrateItemText: (rawText: string) => Promise<string>;
  /** Moves an item before item `beforeId` in the item list. */
  readonly handleMoveItem: (itemId: number, beforeId: number) => Promise<boolean>;
  readonly handlePreviewEquipItem: (slot: string, rawText: string) => Promise<ItemDiffPreview>;
  readonly handlePreviewUpdateItemText: (slot: string, rawText: string) => Promise<ItemDiffPreview>;
  readonly handleSetCharacterRune: (slot: string, runeName: string | null) => Promise<boolean>;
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
  readonly handleToggleItemModLine: (itemId: number, line: CardLineRef) => Promise<boolean>;
  readonly handleUnequipSlot: (slot: string) => Promise<boolean>;
  readonly handleUpdateItemById: (itemId: number, rawText: string) => Promise<boolean>;
  readonly handleUpdateItemCraft: (itemId: number, patch: ItemCraftPatch) => Promise<boolean>;
  readonly handleUpdateItemText: (slot: string, rawText: string) => Promise<boolean>;
}

/** Item equip, pool, preview, variant, roll, rune, and crafting edit handlers. */
function createItemEdits(client: IpcClient, runners: ItemEditRunners): ItemEdits {
  const { edit, editBatch, editWithError } = runners;
  return {
    handleAddItem: async (rawText) => edit(async () => client.addItem(rawText)),
    handleAddSharedItem: async (id) => edit(async () => client.addSharedItem(id)),
    handleApplyItemAffix: async (itemId, request) =>
      edit(async () => client.applyItemAffix(itemId, request)),
    handleCraftClusterJewel: async (spec) =>
      editWithError(async () => client.craftClusterJewel(spec)),
    handleDeleteItem: async (itemId) => edit(async () => client.deleteItem(itemId)),
    handleDeleteItems: async (itemIds) =>
      // A batch does not run after another build replaced the build of the IDs.
      editBatch(async (apply) => {
        apply(await client.deleteItems(itemIds));
        return true;
      }),
    handleDuplicatePoolItem: async (itemId) => edit(async () => client.duplicatePoolItem(itemId)),
    handleEquipCustomItem: async (slot, rawText) =>
      edit(async () => client.equipCustomItem(slot, rawText)),
    handleEquipPoolItem: async (itemId, slot) =>
      edit(async () => client.equipPoolItem(itemId, slot)),
    handleMigrateItemText: async (rawText) => client.migratedItemText(rawText),
    handleMoveItem: async (itemId, beforeId) => edit(async () => client.moveItem(itemId, beforeId)),
    handlePreviewEquipItem: async (slot, rawText) => client.previewEquipItem(slot, rawText),
    handlePreviewUpdateItemText: async (slot, rawText) =>
      client.previewUpdateItemText(slot, rawText),
    handleSetCharacterRune: async (slot, runeName) =>
      edit(async () => client.setCharacterRune(slot, runeName)),
    handleSetItemModRange: async (itemId, lineId, value) =>
      edit(async () => client.setItemModRange(itemId, lineId, value)),
    handleSetItemRune: async (itemId, socketIndex, runeName) =>
      edit(async () => client.setItemRune(itemId, socketIndex, runeName)),
    handleSetItemVariant: async (itemId, variant) =>
      edit(async () => client.setItemVariant(itemId, variant)),
    handleSetItemVariantSlot: async (itemId, slot, variantId) =>
      edit(async () => client.setItemVariantSlot(itemId, slot, variantId)),
    handleToggleFlask: async (slot) => edit(async () => client.toggleFlask(slot)),
    handleToggleItemModLine: async (itemId, line) =>
      edit(async () => client.toggleItemModLine(itemId, line)),
    handleUnequipSlot: async (slot) => edit(async () => client.unequipSlot(slot)),
    handleUpdateItemById: async (itemId, rawText) =>
      edit(async () => client.updateItemById(itemId, rawText)),
    handleUpdateItemCraft: async (itemId, patch) =>
      edit(async () => client.updateItemCraft(itemId, patch)),
    handleUpdateItemText: async (slot, rawText) =>
      edit(async () => client.updateItemText(slot, rawText)),
  };
}

/** Tracks the latest committed build and applies updates while clearing the notice banner. */
function useApplyBuild(
  build: BuildView | undefined,
  setBuild: (build: BuildView) => void,
  setNotice: (message: string) => void,
): {
  readonly applyBuild: (next: BuildView) => void;
  readonly latestBuildRef: { readonly current: BuildView | undefined };
} {
  const latestBuildRef = useRef(build);
  useEffect(() => {
    latestBuildRef.current = build;
  }, [build]);
  const applyBuild = useCallback(
    (next: BuildView) => {
      latestBuildRef.current = next;
      setBuild(next);
      setNotice("");
    },
    [setBuild, setNotice],
  );
  return { applyBuild, latestBuildRef };
}

export { createItemEdits, currentExport, useApplyBuild };
export type { ExportEntry, ItemEditRunners, ItemEdits };
