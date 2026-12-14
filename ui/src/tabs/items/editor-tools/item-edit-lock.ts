// Handler wrappers forward arbitrary tuple args to async IPC edit callbacks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useCallback, useRef, useState } from "react";
import type { ItemEdits } from "../../../state/edits/item-edits";

/** The edits of the structured controls of the display item. */
type ItemControlHandlers = Pick<
  ItemEdits,
  | "handleAddItemImplicit"
  | "handleApplyItemAffix"
  | "handleCorruptItem"
  | "handleEnchantItem"
  | "handleSetItemAffixSlot"
  | "handleSetItemModRange"
  | "handleSetItemRune"
  | "handleSetItemVariant"
  | "handleSetItemVariantSlot"
  | "handleUpdateItemCraft"
>;

interface ExclusiveEditLock {
  readonly saving: boolean;
  readonly runExclusive: (edit: () => Promise<boolean>) => Promise<boolean>;
}

/** Runs one async item edit at a time so rapid clicks cannot overlap an in-flight IPC edit. */
function useExclusiveEdit(): ExclusiveEditLock {
  const [saving, setSaving] = useState(false);
  const savingRef = useRef(false);
  const runExclusive = useCallback(async (edit: () => Promise<boolean>): Promise<boolean> => {
    if (savingRef.current) {
      return false;
    }
    savingRef.current = true;
    setSaving(true);
    try {
      return await edit();
    } finally {
      savingRef.current = false;
      setSaving(false);
    }
  }, []);
  return { runExclusive, saving };
}

/** Wraps every structured item control handler with an in-flight or precondition gate. */
function guardControlHandlers(
  handlers: ItemControlHandlers,
  run: (edit: () => Promise<boolean>) => Promise<boolean>,
): ItemControlHandlers {
  return {
    handleAddItemImplicit: async (...args) =>
      run(async () => handlers.handleAddItemImplicit(...args)),
    handleApplyItemAffix: async (...args) =>
      run(async () => handlers.handleApplyItemAffix(...args)),
    handleCorruptItem: async (...args) => run(async () => handlers.handleCorruptItem(...args)),
    handleEnchantItem: async (...args) => run(async () => handlers.handleEnchantItem(...args)),
    handleSetItemAffixSlot: async (...args) =>
      run(async () => handlers.handleSetItemAffixSlot(...args)),
    handleSetItemModRange: async (...args) =>
      run(async () => handlers.handleSetItemModRange(...args)),
    handleSetItemRune: async (...args) => run(async () => handlers.handleSetItemRune(...args)),
    handleSetItemVariant: async (...args) =>
      run(async () => handlers.handleSetItemVariant(...args)),
    handleSetItemVariantSlot: async (...args) =>
      run(async () => handlers.handleSetItemVariantSlot(...args)),
    handleUpdateItemCraft: async (...args) =>
      run(async () => handlers.handleUpdateItemCraft(...args)),
  };
}

export { guardControlHandlers, useExclusiveEdit };
export type { ItemControlHandlers };
