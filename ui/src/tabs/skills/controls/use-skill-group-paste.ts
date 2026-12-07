// Clipboard events are mutable DOM types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useCallback, useEffect, useState } from "react";
import type { SkillGroupPaste } from "../../../backend/types/gems";
import { parseSkillGroupText } from "./skill-group-clipboard";

const NO_SKILL_GROUP = "The clipboard has no skill group.";
const CLIPBOARD_BLOCKED = "Cannot read the clipboard. Press Ctrl+V on the Skills tab.";

/** Whether a paste goes to a text field instead of the skill groups. */
function isEditableTarget(target: EventTarget | null): boolean {
  return (
    target instanceof HTMLInputElement ||
    target instanceof HTMLTextAreaElement ||
    target instanceof HTMLSelectElement ||
    (target instanceof HTMLElement && target.isContentEditable)
  );
}

interface SkillGroupPasteState {
  /** Why the last paste did nothing. `undefined` after a paste that worked. */
  readonly message: string | undefined;
  /** Reads the clipboard and pastes its skill group. */
  readonly pasteFromClipboard: () => Promise<void>;
}

/**
 * Pastes a copied skill group with `Ctrl+V` outside text fields while the Skills tab shows, and
 * with the Paste Group button.
 */
function useSkillGroupPaste(
  canEdit: boolean,
  onPaste: (paste: SkillGroupPaste) => Promise<boolean>,
): SkillGroupPasteState {
  const [message, setMessage] = useState<string>();
  const pasteText = useCallback(
    async (text: string): Promise<void> => {
      const paste = parseSkillGroupText(text);
      if (paste === undefined) {
        setMessage(NO_SKILL_GROUP);
        return;
      }
      setMessage(undefined);
      await onPaste(paste);
    },
    [onPaste],
  );

  useEffect(() => {
    function handlePaste(event: ClipboardEvent): void {
      const text = event.clipboardData?.getData("text/plain") ?? "";
      if (!canEdit || isEditableTarget(event.target) || text.trim() === "") {
        return;
      }
      event.preventDefault();
      void pasteText(text);
    }
    document.addEventListener("paste", handlePaste);
    return (): void => {
      document.removeEventListener("paste", handlePaste);
    };
  }, [canEdit, pasteText]);

  const pasteFromClipboard = useCallback(async (): Promise<void> => {
    let text = "";
    try {
      text = await navigator.clipboard.readText();
    } catch {
      setMessage(CLIPBOARD_BLOCKED);
      return;
    }
    await pasteText(text);
  }, [pasteText]);

  return { message, pasteFromClipboard };
}

export { useSkillGroupPaste };
