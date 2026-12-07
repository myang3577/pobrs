// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { SkillGroupPaste } from "../../../backend/types/gems";
import { useSkillGroupPaste } from "./use-skill-group-paste";

interface SkillGroupPasteControlProps {
  readonly canEdit: boolean;
  readonly onPaste: (paste: SkillGroupPaste) => Promise<boolean>;
}

/** The Paste Group button. `Ctrl+V` outside text fields pastes too. */
function SkillGroupPasteControl({ canEdit, onPaste }: SkillGroupPasteControlProps): JSX.Element {
  const { message, pasteFromClipboard } = useSkillGroupPaste(canEdit, onPaste);
  return (
    <div className="skill-group-paste">
      <button
        type="button"
        disabled={!canEdit}
        title="Paste a copied skill group. Ctrl+V outside text fields pastes too."
        onClick={() => {
          void pasteFromClipboard();
        }}
      >
        Paste Group
      </button>
      {message !== undefined && (
        <span className="muted" role="status">
          {message}
        </span>
      )}
    </div>
  );
}

export { SkillGroupPasteControl };
