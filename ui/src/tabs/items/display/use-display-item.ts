// The open count starts at zero and counts up by one.
/* oxlint-disable eslint/no-magic-numbers */

// The openers of the display item of the Items tab.

import type { ItemEdits } from "../../../state/edits/item-edits";
import { useItemClipboardShortcuts } from "../card/clipboard/use-item-clipboard-shortcuts";
import { useState } from "react";

type DisplayItemEdits = Pick<
  ItemEdits,
  "handleMigrateItemText" | "handleOpenBuildItem" | "handleOpenItemText"
>;

interface DisplayItemOpeners {
  /** Changes when another item opens, so the controls of the last item reset. */
  readonly openCount: number;
  /** Feedback of the last Items tab copy or paste shortcut. */
  readonly clipboardStatus: string | undefined;
  /** Shows a copy of build item `itemId` (a double-click in the item list, or E over a slot). */
  readonly handleOpenBuildItem: (itemId: number) => void;
  /** Shows the normalised item `rawText` (a double-click in a database or the shared items). */
  readonly handleOpenItemText: (rawText: string) => void;
  /**
   * Shows the new item `rawText`. A normalised item takes what it takes from the equipped item of
   * its slot first (`ItemsTabClass:CreateDisplayItemFromRaw`). Resolves to whether it shows.
   */
  readonly openItemText: (rawText: string, normalise: boolean) => Promise<boolean>;
}

/** Normalised item text, or the text as it is when the backend cannot normalise it. */
async function normalised(edits: DisplayItemEdits, rawText: string): Promise<string> {
  try {
    return await edits.handleMigrateItemText(rawText);
  } catch {
    return rawText;
  }
}

/**
 * The openers of the display item, and the clipboard shortcuts of the Items tab: Ctrl+V outside a
 * text field shows the pasted item.
 */
function useDisplayItemOpeners(edits: DisplayItemEdits, canEdit: boolean): DisplayItemOpeners {
  const [openCount, setOpenCount] = useState(0);
  function opened(shown: boolean): boolean {
    if (shown) {
      setOpenCount((count) => count + 1);
    }
    return shown;
  }
  async function openItemText(rawText: string, normalise: boolean): Promise<boolean> {
    let text = rawText;
    if (normalise) {
      text = await normalised(edits, rawText);
    }
    return opened(await edits.handleOpenItemText(text));
  }
  async function openBuildItem(itemId: number): Promise<void> {
    opened(await edits.handleOpenBuildItem(itemId));
  }
  function handleOpenItemText(rawText: string): void {
    void openItemText(rawText, true);
  }
  const clipboardStatus = useItemClipboardShortcuts({
    enabled: canEdit,
    onPasteItem: handleOpenItemText,
  });
  return {
    clipboardStatus,
    handleOpenBuildItem: (itemId) => {
      void openBuildItem(itemId);
    },
    handleOpenItemText,
    openCount,
    openItemText,
  };
}

export { useDisplayItemOpeners };
export type { DisplayItemOpeners };
