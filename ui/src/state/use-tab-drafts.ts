import { useMemo, useState } from "react";
import type { CustomModBlockView } from "../backend/types";

/** A custom modifier block with a stable React key. */
interface KeyedModBlock extends CustomModBlockView {
  readonly key: number;
}

/**
 * Keeps one unsaved draft and the scope it belongs to, for example the build generation and the
 * saved value. A draft of another scope is stale.
 */
interface DraftSlot<TValue> {
  /**
   * The kept draft of the scope. A read of another scope drops the kept draft: a save, an undo,
   * or a new build replaced the saved value that the draft started from.
   */
  readonly read: (scope: string) => TValue | undefined;
  readonly write: (scope: string, value: TValue) => void;
}

/**
 * Unsaved drafts of tabs that the workspace unmounts on a tab switch. A new build, a save, or an
 * undo of the saved value changes the scope, so the draft no longer applies.
 */
interface TabDrafts {
  readonly notes: DraftSlot<string>;
  readonly customMods: DraftSlot<readonly KeyedModBlock[]>;
}

function createDraftSlot<TValue>(): DraftSlot<TValue> {
  // Holds at most one draft: a write of a new scope drops the draft of the old scope.
  const kept = new Map<string, TValue>();
  return {
    read: (scope) => {
      if (!kept.has(scope)) {
        kept.clear();
      }
      return kept.get(scope);
    },
    write: (scope, value) => {
      kept.clear();
      kept.set(scope, value);
    },
  };
}

/** The draft slots of the workbench. They live as long as the app. */
function useTabDrafts(): TabDrafts {
  return useMemo(() => ({ customMods: createDraftSlot(), notes: createDraftSlot() }), []);
}

/** Like `useState`, but the value stays in the slot when a tab switch unmounts the component. */
function useKeptDraft<TValue>(
  slot: DraftSlot<TValue>,
  scope: string,
  initial: () => TValue,
): readonly [TValue, (next: TValue) => void] {
  const [value, setValue] = useState<TValue>(() => slot.read(scope) ?? initial());
  function update(next: TValue): void {
    slot.write(scope, next);
    setValue(next);
  }
  return [value, update];
}

export { useKeptDraft, useTabDrafts };
export type { KeyedModBlock, TabDrafts };
