// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { useRef, useState } from "react";
import { CardLayout } from "./card/CardLayout";
import type { ItemView } from "../../backend/types";
import type { JSX } from "react";
import type { PreviewEquipFn } from "./pool/use-item-diff-preview";
import { RawItemEditForm } from "./editor-tools/RawItemEditForm";
import { useItemDiffPreview } from "./pool/use-item-diff-preview";

interface ItemEditorProps {
  readonly buildRevision: number;
  readonly item: ItemView;
  readonly onSave: (slot: string, rawText: string) => Promise<boolean>;
  readonly onPreview: PreviewEquipFn | undefined;
}

function previewTextOf(draft: string | undefined, unchanged: boolean): string | undefined {
  if (draft === undefined || unchanged) {
    return undefined;
  }
  return draft;
}

/** Raw item text of a slot. Edit shows a text field, live stat-diff badges, and Save. */
function ItemEditor({ buildRevision, item, onSave, onPreview }: ItemEditorProps): JSX.Element {
  const [draft, setDraft] = useState<string>();
  const [saving, setSaving] = useState(false);
  const savingRef = useRef(false);
  const unchanged = draft !== undefined && draft.trim() === item.raw.trim();
  const diff = useItemDiffPreview(onPreview, {
    rawText: previewTextOf(draft, unchanged),
    revision: buildRevision,
    slot: item.slot,
  });

  if (draft === undefined) {
    return (
      <CardLayout raw={item.raw}>
        <div className="item-editor">
          <pre aria-label="Item text">{item.raw}</pre>
          <button
            type="button"
            onClick={() => {
              setDraft(item.raw);
            }}
          >
            Edit item text
          </button>
        </div>
      </CardLayout>
    );
  }
  async function save(text: string): Promise<void> {
    if (savingRef.current) {
      return;
    }
    savingRef.current = true;
    setSaving(true);
    try {
      if (await onSave(item.slot, text)) {
        setDraft(undefined);
      }
    } finally {
      savingRef.current = false;
      setSaving(false);
    }
  }
  return (
    <CardLayout raw={draft} deltas={diff?.deltas} diffSlot={diff?.slot}>
      <RawItemEditForm
        formLabel="Edit item"
        textareaLabel="Edit item text"
        saveLabel="Save item"
        draft={draft}
        unchanged={unchanged}
        saving={saving}
        onDraftChange={setDraft}
        onSubmit={() => {
          void save(draft);
        }}
        onCancel={() => {
          setDraft(undefined);
        }}
      />
    </CardLayout>
  );
}

export { ItemEditor };
