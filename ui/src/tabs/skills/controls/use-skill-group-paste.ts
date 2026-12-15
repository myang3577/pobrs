// Pastes a copied skill group with Ctrl+V outside text fields while the Skills tab shows.

// Clipboard events are mutable DOM types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { isModalOpen, isTextEditing } from "../../../state/use-history-shortcuts";
import type { SkillGroupPaste } from "../../../backend/types/gems";
import { parseSkillGroupText } from "./skill-group-clipboard";
import { useEffect } from "react";

/** Pastes a copied skill group with `Ctrl+V` outside text fields while the Skills tab shows. */
function useSkillGroupPaste(
  canEdit: boolean,
  onPaste: (paste: SkillGroupPaste) => Promise<void>,
): void {
  useEffect(() => {
    function handlePaste(event: ClipboardEvent): void {
      const text = event.clipboardData?.getData("text/plain") ?? "";
      if (!canEdit || isTextEditing(event.target) || isModalOpen() || text.trim() === "") {
        return;
      }
      const paste = parseSkillGroupText(text);
      if (paste === undefined) {
        return;
      }
      event.preventDefault();
      void onPaste(paste);
    }
    document.addEventListener("paste", handlePaste);
    return (): void => {
      document.removeEventListener("paste", handlePaste);
    };
  }, [canEdit, onPaste]);
}

export { useSkillGroupPaste };
