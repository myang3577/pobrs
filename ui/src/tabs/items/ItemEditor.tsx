// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useRef, useState } from "react";
import { CardLayout } from "./card/CardLayout";
import { ItemEditorTools } from "./editor-tools/ItemEditorTools";
import type { ItemView } from "../../backend/types";
import type { JSX } from "react";

interface ItemEditorProps {
  readonly item: ItemView;
  readonly onSave: (slot: string, rawText: string) => Promise<boolean>;
}

/** Raw item text of a slot. Edit shows a text field and Save updates the item text in place. */
function ItemEditor({ item, onSave }: ItemEditorProps): JSX.Element {
  const [draft, setDraft] = useState<string>();
  const [saving, setSaving] = useState(false);
  const savingRef = useRef(false);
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
  const unchanged = draft.trim() === item.raw.trim();
  return (
    <CardLayout raw={draft}>
      <form
        aria-label="Edit item"
        className="item-editor"
        onSubmit={(event) => {
          event.preventDefault();
          void save(draft);
        }}
      >
        <ItemEditorTools text={draft} disabled={saving} onChange={setDraft} />
        <textarea
          aria-label="Edit item text"
          rows={12}
          value={draft}
          disabled={saving}
          onChange={(event) => {
            setDraft(event.target.value);
          }}
        />
        <div className="form-row">
          <button type="submit" disabled={saving || unchanged || draft.trim() === ""}>
            Save item
          </button>
          <button
            type="button"
            disabled={saving}
            onClick={() => {
              setDraft(undefined);
            }}
          >
            Cancel
          </button>
        </div>
      </form>
    </CardLayout>
  );
}

export { ItemEditor };
