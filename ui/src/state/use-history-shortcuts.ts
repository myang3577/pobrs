// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect } from "react";

interface HistoryShortcuts {
  readonly canUndo: boolean;
  readonly canRedo: boolean;
  readonly onUndo: () => void;
  readonly onRedo: () => void;
}

/** Input types that do not edit text. A shortcut works while one has the focus. */
const NON_TEXT_INPUT_TYPES: ReadonlySet<string> = new Set([
  "button",
  "checkbox",
  "color",
  "file",
  "radio",
  "range",
  "reset",
  "submit",
]);

/** Whether the element has its own text editing, with its own undo. */
function isTextEditing(target: EventTarget | null): boolean {
  if (!(target instanceof HTMLElement)) {
    return false;
  }
  return (
    (target instanceof HTMLInputElement && !NON_TEXT_INPUT_TYPES.has(target.type)) ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement ||
    target.isContentEditable ||
    target.closest('[contenteditable="true"], [contenteditable=""]') !== null
  );
}

/** Whether a dialog is open. The build behind it must not change. */
function isModalOpen(): boolean {
  return document.querySelector('[role="dialog"], [aria-modal="true"]') !== null;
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
      if (action === undefined || isTextEditing(event.target) || isModalOpen()) {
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

export { isModalOpen, isTextEditing, useHistoryShortcuts };
