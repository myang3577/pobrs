// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useRef } from "react";
import { isModalOpen } from "./use-history-shortcuts";

/** Whether the event is Ctrl or Cmd+S, without Shift or Alt. */
function isSaveKey(event: KeyboardEvent): boolean {
  return (
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    !event.shiftKey &&
    event.key.toLowerCase() === "s"
  );
}

type SaveAction = () => Promise<void> | void;

/**
 * Ctrl or Cmd+S saves the build, also from a text field. The shortcut never opens the save
 * dialog of the webview. It does nothing while a dialog is open, without a build to save, for a
 * held key, or while the previous save runs.
 */
function useSaveShortcut(onSave?: SaveAction): void {
  const saveRef = useRef(onSave);
  const savingRef = useRef(false);
  useEffect(() => {
    saveRef.current = onSave;
  }, [onSave]);
  useEffect(() => {
    async function settle(pending: Promise<void>): Promise<void> {
      savingRef.current = true;
      try {
        await pending;
      } finally {
        savingRef.current = false;
      }
    }
    function onKeyDown(event: KeyboardEvent): void {
      if (!isSaveKey(event)) {
        return;
      }
      event.preventDefault();
      const action = saveRef.current;
      if (event.repeat || action === undefined || savingRef.current || isModalOpen()) {
        return;
      }
      const pending = action();
      if (pending instanceof Promise) {
        void settle(pending);
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, []);
}

export { useSaveShortcut };
