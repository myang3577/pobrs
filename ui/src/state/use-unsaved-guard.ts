import { useCallback, useState } from "react";

/** Guards build-replacing actions when the active build has unsaved changes. */
interface UnsavedGuard {
  /** Pending destructive action awaiting user confirmation, or `undefined` when idle. */
  readonly pending: (() => void) | undefined;
  /** Runs `action` immediately when clean, or holds it for confirmation when dirty. */
  readonly request: (action: () => void) => void;
  /** Runs the pending action and closes the prompt. */
  readonly confirm: () => void;
  /** Dismisses the prompt without running the pending action. */
  readonly cancel: () => void;
}

/** Prompts before replacing the active build when `dirty` is true. */
function useUnsavedGuard(dirty: boolean): UnsavedGuard {
  const [pending, setPending] = useState<(() => void) | undefined>();
  const request = useCallback(
    (action: () => void): void => {
      if (dirty) {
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

export { useUnsavedGuard };
