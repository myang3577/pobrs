// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect } from "react";

interface HistoryShortcuts {
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  readonly onUndo: () => void;
  readonly onRedo: () => void;
}

/** Whether the element has its own text editing, with its own undo. */
function isTextEditing(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement ||
    target.isContentEditable
  );
}

type HistoryKey = "undo" | "redo" | undefined;

/** Ctrl or Cmd+Z undoes. Ctrl or Cmd+Shift+Z and Ctrl+Y redo. */
function historyKey(event: KeyboardEvent): HistoryKey {
  if (!(event.ctrlKey || event.metaKey) || event.altKey) {
    return undefined;
  }
  const key = event.key.toLowerCase();
  if (key === "z" && event.shiftKey) {
    return "redo";
  }
  if (key === "z") {
    return "undo";
  }
  if (key === "y" && event.ctrlKey && !event.shiftKey) {
    return "redo";
  }
  return undefined;
}

/**
 * Undo and redo with the keyboard. A shortcut in an input, text area, or select box stays with
 * the native text editing.
 */
function useHistoryShortcuts({ canUndo, canRedo, onUndo, onRedo }: HistoryShortcuts): void {
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      const action = historyKey(event);
      if (action === undefined || isTextEditing(event.target)) {
        return;
      }
      event.preventDefault();
      if (action === "undo" && canUndo) {
        onUndo();
      } else if (action === "redo" && canRedo) {
        onRedo();
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [canRedo, canUndo, onRedo, onUndo]);
}

export { useHistoryShortcuts };
