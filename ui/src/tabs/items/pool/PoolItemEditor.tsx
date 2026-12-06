// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { useRef, useState } from "react";
import type { BuildItemView } from "../../../backend/types";
import { CardLayout } from "../card/CardLayout";
import type { JSX } from "react";
import { RawItemEditForm } from "../editor-tools/RawItemEditForm";

interface PoolItemEditorProps {
  readonly item: BuildItemView;
  readonly onSave: (itemId: number, rawText: string) => Promise<boolean>;
  readonly onClose: () => void;
}

/** Inline editor for updating any build item or tree jewel by ID. */
function PoolItemEditor({ item, onSave, onClose }: PoolItemEditorProps): JSX.Element {
  const [draft, setDraft] = useState(item.raw);
  const [saving, setSaving] = useState(false);
  const savingRef = useRef(false);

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
      <RawItemEditForm
        formLabel="Edit pool item"
        textareaLabel="Edit pool item text"
        saveLabel="Save pool item"
        draft={draft}
        unchanged={draft.trim() === item.raw.trim()}
        saving={saving}
        onDraftChange={setDraft}
        onSubmit={() => {
          void save(draft);
        }}
        onCancel={onClose}
      />
    </CardLayout>
  );
}

export { PoolItemEditor };
