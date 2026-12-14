// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { isModalOpen, isTextEditing } from "../../../../state/use-history-shortcuts";
import {
  itemCopyTarget,
  itemDisplayName,
  looksLikeItemText,
  normalizeItemText,
  writeItemText,
} from "./item-clipboard";
import { useEffect, useEffectEvent, useState } from "react";

interface ItemClipboardOptions {
  /** Whether a build is open. Without one, the shortcuts do nothing. */
  readonly enabled: boolean;
  /** Called with normalized item text when the user pastes an item outside a text field. */
  readonly onPasteItem: (rawText: string) => void;
}

function isCopyKey(event: KeyboardEvent): boolean {
  return (
    (event.ctrlKey || event.metaKey) &&
    !event.altKey &&
    !event.shiftKey &&
    event.key.toLowerCase() === "c"
  );
}

function hasTextSelection(): boolean {
  return (globalThis.getSelection()?.toString() ?? "") !== "";
}

async function copyTargetItem(onStatus: (message: string) => void): Promise<void> {
  const raw = itemCopyTarget();
  if (raw === undefined) {
    return;
  }
  if (await writeItemText(raw)) {
    onStatus(`Copied item: ${itemDisplayName(raw)}`);
  } else {
    onStatus("Could not copy the item text to the clipboard.");
  }
}

/**
 * Items tab clipboard shortcuts, like PoB: Ctrl/Cmd+C copies the hovered or selected item, and
 * pasting item text outside a text field shows it as the display item. Text fields keep
 * their native copy and paste. Returns feedback of the last copy or paste.
 */
function useItemClipboardShortcuts(options: ItemClipboardOptions): string | undefined {
  const { enabled, onPasteItem } = options;
  const [status, setStatus] = useState<string>();
  const handleKeyDown = useEffectEvent((event: KeyboardEvent): void => {
    if (!isCopyKey(event) || isTextEditing(event.target) || hasTextSelection()) {
      return;
    }
    if (itemCopyTarget() === undefined || isModalOpen()) {
      return;
    }
    event.preventDefault();
    void copyTargetItem(setStatus);
  });
  const handlePaste = useEffectEvent((event: ClipboardEvent): void => {
    if (isTextEditing(event.target) || isModalOpen()) {
      return;
    }
    const text = event.clipboardData?.getData("text/plain") ?? "";
    event.preventDefault();
    if (!looksLikeItemText(text)) {
      setStatus("Pasted text is not a Path of Exile item.");
      return;
    }
    const raw = normalizeItemText(text);
    onPasteItem(raw);
    setStatus(`Pasted item: ${itemDisplayName(raw)}`);
  });

  useEffect(() => {
    if (!enabled) {
      return (): void => {
        // No listeners without a build.
      };
    }
    document.addEventListener("keydown", handleKeyDown);
    document.addEventListener("paste", handlePaste);
    return (): void => {
      document.removeEventListener("keydown", handleKeyDown);
      document.removeEventListener("paste", handlePaste);
    };
  }, [enabled]);
  return status;
}

export { useItemClipboardShortcuts };
