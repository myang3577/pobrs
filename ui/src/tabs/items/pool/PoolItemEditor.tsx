// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly control metadata and rune catalogs.

import type { BuildItemView, Game, RuneOption } from "../../../backend/types";
import { useRef, useState } from "react";
import { CardLayout } from "../card/CardLayout";
import type { ItemControlHandlers } from "../ItemControls";
import { ItemControls } from "../ItemControls";
import type { JSX } from "react";
import { RawItemEditForm } from "../editor-tools/RawItemEditForm";

const NO_RUNES: readonly RuneOption[] = [];

/** A structured edit refreshes the item text, which would discard unsaved raw text edits. */
const DIRTY_DRAFT_REASON = "Save or discard raw text edits before using structured controls";

function lockedReasonOf(unchanged: boolean): string | undefined {
  if (unchanged) {
    return undefined;
  }
  return DIRTY_DRAFT_REASON;
}

interface PoolItemEditorProps {
  readonly game: Game;
  readonly item: BuildItemView;
  readonly runesCatalog?: readonly RuneOption[] | undefined;
  readonly controlHandlers?: ItemControlHandlers | undefined;
  readonly onSave: (itemId: number, rawText: string) => Promise<boolean>;
  readonly onClose: () => void;
}

/** Inline editor for any build item or tree jewel by ID, with variant/roll/rune controls. */
function PoolItemEditor({
  game,
  item,
  runesCatalog = NO_RUNES,
  controlHandlers,
  onSave,
  onClose,
}: PoolItemEditorProps): JSX.Element {
  const [draft, setDraft] = useState(item.raw);
  const [saving, setSaving] = useState(false);
  const savingRef = useRef(false);
  const unchanged = draft.trim() === item.raw.trim();

  async function save(text: string): Promise<void> {
    if (savingRef.current) {
      return;
    }
    savingRef.current = true;
    setSaving(true);
    try {
      if (await onSave(item.id, text)) {
        onClose();
      }
    } finally {
      savingRef.current = false;
      setSaving(false);
    }
  }

  return (
    <CardLayout raw={draft}>
      <div className="item-editor">
        {controlHandlers !== undefined && (
          <ItemControls
            game={game}
            itemId={item.id}
            controls={item.controls}
            runesCatalog={runesCatalog}
            disabled={saving}
            lockedReason={lockedReasonOf(unchanged)}
            handlers={controlHandlers}
          />
        )}
        <RawItemEditForm
          formLabel="Edit pool item"
          textareaLabel="Edit pool item text"
          saveLabel="Save pool item"
          draft={draft}
          unchanged={unchanged}
          saving={saving}
          onDraftChange={setDraft}
          onSubmit={() => {
            void save(draft);
          }}
          onCancel={onClose}
        />
      </div>
    </CardLayout>
  );
}

export { PoolItemEditor };
