// Handler wrappers forward arbitrary tuple args to async IPC edit callbacks.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useCallback, useRef, useState } from "react";
import type { ItemControlHandlers } from "../ItemControls";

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

function wrapOptional<Args extends readonly unknown[]>(
  edit: ((...args: Args) => Promise<boolean>) | undefined,
  run: (edit: () => Promise<boolean>) => Promise<boolean>,
): ((...args: Args) => Promise<boolean>) | undefined {
  if (edit === undefined) {
    return undefined;
  }
  return async (...args) => run(async () => edit(...args));
}

/** Wraps every structured item control handler with an in-flight or precondition gate. */
function guardControlHandlers(
  handlers: ItemControlHandlers,
  run: (edit: () => Promise<boolean>) => Promise<boolean>,
): ItemControlHandlers {
  return {
    handleApplyItemAffix: wrapOptional(handlers.handleApplyItemAffix, run),
    handleSetItemModRange: async (...args) =>
      run(async () => handlers.handleSetItemModRange(...args)),
    handleSetItemRune: async (...args) => run(async () => handlers.handleSetItemRune(...args)),
    handleSetItemVariant: async (...args) =>
      run(async () => handlers.handleSetItemVariant(...args)),
    handleSetItemVariantSlot: wrapOptional(handlers.handleSetItemVariantSlot, run),
    handleUpdateItemCraft: wrapOptional(handlers.handleUpdateItemCraft, run),
  };
}

export { guardControlHandlers, useExclusiveEdit };
