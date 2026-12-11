import { useCallback, useState } from "react";
import type { Workbench } from "../use-workbench";
import { hasUnsavedDrafts } from "../use-tab-drafts";

type UnsavedWork = Pick<Workbench, "build" | "buildGeneration" | "drafts" | "imported">;

/** Guards build-replacing actions when the active build has unsaved changes. */
interface UnsavedGuard {
  /** Pending destructive action awaiting user confirmation, or `undefined` when idle. */
  readonly pending: (() => void) | undefined;
  /**
   * Runs `action` immediately when clean, or holds it for confirmation when dirty or when
   * `losesWork` is true.
   */
  readonly request: (action: () => void, losesWork?: boolean) => void;
  /** Runs the pending action and closes the prompt. */
  readonly confirm: () => void;
  /** Dismisses the prompt without running the pending action. */
  readonly cancel: () => void;
}

/** Whether a tab has text that the build does not have yet. */
function hasUnsavedText({
  build,
  buildGeneration,
  drafts,
}: Omit<UnsavedWork, "imported">): boolean {
  return build !== undefined && hasUnsavedDrafts(drafts, buildGeneration, build);
}

/** Whether the build has changes that a replacement drops: unsaved edits or an unsaved draft. */
function hasUnsavedChanges(work: Omit<UnsavedWork, "imported">): boolean {
  return (work.build?.is_dirty ?? false) || hasUnsavedText(work);
}

/**
 * Whether a game switch would lose work that `is_dirty` does not cover: an imported build without
 * a saved name, or an unsaved draft.
 */
function hasUnsavedWork(work: UnsavedWork): boolean {
  const isUnsavedImport = work.imported && work.build?.active_build_name === null;
  return isUnsavedImport || hasUnsavedText(work);
}

/** Prompts before replacing the active build when `dirty` is true. */
function useUnsavedGuard(dirty: boolean): UnsavedGuard {
  const [pending, setPending] = useState<(() => void) | undefined>();
  const request = useCallback(
    (action: () => void, losesWork = false): void => {
      if (dirty || losesWork) {
        setPending(() => action);
      } else {
        action();
      }
    },
    [dirty],
  );
  const confirm = useCallback((): void => {
    const action = pending;
    setPending(undefined);
    action?.();
  }, [pending]);
  const cancel = useCallback((): void => {
    setPending(undefined);
  }, []);
  return { cancel, confirm, pending, request };
}

export { hasUnsavedChanges, hasUnsavedText, hasUnsavedWork, useUnsavedGuard };
export type { UnsavedGuard };
