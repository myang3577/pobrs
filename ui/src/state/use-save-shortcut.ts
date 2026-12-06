// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { isModalOpen } from "./use-history-shortcuts";
import { useEffect } from "react";

/** Whether the event is Ctrl or Cmd+S, without Shift or Alt. */
function isSaveKey(event: KeyboardEvent): boolean {
  return (
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    !event.shiftKey &&
    event.key.toLowerCase() === "s"
  );
}

/**
 * Ctrl or Cmd+S saves the build, also from a text field. The shortcut never opens the save
 * dialog of the webview. It does nothing while a dialog is open or without a build to save.
 */
function useSaveShortcut(onSave?: () => void): void {
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (!isSaveKey(event)) {
        return;
      }
      event.preventDefault();
      if (onSave !== undefined && !isModalOpen()) {
        onSave();
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [onSave]);
}

export { useSaveShortcut };
