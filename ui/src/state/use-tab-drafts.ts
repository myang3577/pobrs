import type { BuildView, CustomModBlockView } from "../backend/types";
import { useMemo, useState } from "react";
import type { BuildPlannerDraft } from "../tabs/import/planner/use-build-planner";

/** A custom modifier block with a stable React key. */
interface KeyedModBlock extends CustomModBlockView {
  readonly key: number;
}

/**
 * Keeps one unsaved draft and the scope it belongs to, for example the build generation and the
 * saved value. A draft of another scope is stale.
 */
interface DraftSlot<TValue> {
  /** Whether the slot keeps a draft of the scope. */
  readonly has: (scope: string) => boolean;
  readonly clear: () => void;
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
  /** Text of the notes that is on its way to the backend. The scope is the build generation. */
  readonly notes: DraftSlot<string>;
  /** Text height of the notes. Not unsaved work. The scope is the build generation. */
  readonly notesZoom: DraftSlot<number>;
  readonly customMods: DraftSlot<readonly KeyedModBlock[]>;
  /**
   * Controls of the build planner export. They are not build data, so they are not unsaved. The
   * scope is the build generation.
   */
  readonly buildPlanner: DraftSlot<BuildPlannerDraft>;
}

function createDraftSlot<TValue>(): DraftSlot<TValue> {
  // Holds at most one draft: a write of a new scope drops the draft of the old scope.
  const kept = new Map<string, TValue>();
  return {
    clear: () => {
      kept.clear();
    },
    has: (scope) => kept.has(scope),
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
  return useMemo(
    () => ({
      buildPlanner: createDraftSlot(),
      customMods: createDraftSlot(),
      notes: createDraftSlot(),
      notesZoom: createDraftSlot(),
    }),
    [],
  );
}

/** The scope of a custom modifier draft: the build generation, config set, and saved blocks. */
function customModsScope(buildGeneration: number, build: BuildView): string {
  const blocks = JSON.stringify(build.custom_mod_blocks);
  return `${buildGeneration}|${build.active_config_set}|${blocks}`;
}

/** Whether the build has an unsaved draft in any slot. */
function hasUnsavedDrafts(drafts: TabDrafts, buildGeneration: number, build: BuildView): boolean {
  return (
    drafts.notes.has(String(buildGeneration)) ||
    drafts.customMods.has(customModsScope(buildGeneration, build))
  );
}

interface KeptDraftOptions<TValue> {
  readonly slot: DraftSlot<TValue>;
  readonly scope: string;
  readonly initial: () => TValue;
  /** Whether a value equals the saved one. */
  readonly isSaved: (value: TValue) => boolean;
}

/**
 * Like `useState`, but the value stays in the slot when a tab switch unmounts the component. A
 * value that equals the saved one leaves the slot.
 */
function useKeptDraft<TValue>({
  slot,
  scope,
  initial,
  isSaved,
}: KeptDraftOptions<TValue>): readonly [TValue, (next: TValue) => void] {
  const [value, setValue] = useState<TValue>(() => slot.read(scope) ?? initial());
  function update(next: TValue): void {
    if (isSaved(next)) {
      slot.clear();
    } else {
      slot.write(scope, next);
    }
    setValue(next);
  }
  return [value, update];
}

export { customModsScope, hasUnsavedDrafts, useKeptDraft, useTabDrafts };
export type { DraftSlot, KeyedModBlock, TabDrafts };
