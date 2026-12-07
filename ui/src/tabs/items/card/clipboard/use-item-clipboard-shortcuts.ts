// Null slots mirror IPC payloads.
/* oxlint-disable unicorn/no-null */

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
import type { Game } from "../../../../backend/types";
import { compatibleSlotsForItem } from "../../../../header/item-slots";
import { isOptionalCompareSlot } from "../slot-diff";
import { parseItemDisplay } from "../item-display";
import { slotsForGame } from "../../../../header/game-metadata";

interface ItemClipboardOptions {
  /** Whether a build is open. Without one, the shortcuts do nothing. */
  readonly enabled: boolean;
  readonly game: Game;
  /**
   * Called with normalized item text and its first matching slot when the user pastes an item
   * outside a text field. The slot is `null` for jewels and items of unknown type.
   */
  readonly onPasteItem: (rawText: string, slot: string | null) => void;
}

/** The first shown slot that accepts pasted item text, or `null` for jewels and unknown types. */
function pastedItemSlot(game: Game, raw: string): string | null {
  const { baseType, name } = parseItemDisplay(raw);
  const baseName = baseType ?? name;
  if (/\bjewel\b/iu.test(baseName)) {
    return null;
  }
  const compatible = compatibleSlotsForItem({ baseName, game, isJewel: false, raw });
  if (compatible.length === slotsForGame(game).length) {
    return null;
  }
  return compatible.find((slot) => !isOptionalCompareSlot(slot)) ?? null;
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
 * pasting item text outside a text field opens it in the custom item form. Text fields keep
 * their native copy and paste. Returns feedback of the last copy or paste.
 */
function useItemClipboardShortcuts(options: ItemClipboardOptions): string | undefined {
  const { enabled, game, onPasteItem } = options;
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
    onPasteItem(raw, pastedItemSlot(game, raw));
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
