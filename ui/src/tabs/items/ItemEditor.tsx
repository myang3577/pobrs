// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemView } from "../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

interface ItemEditorProps {
  readonly item: ItemView;
  readonly onSave: (slot: string, rawText: string) => Promise<boolean>;
}

/** Raw item text of a slot. Edit shows a text field and Save equips the text into the slot. */
function ItemEditor({ item, onSave }: ItemEditorProps): JSX.Element {
  const [draft, setDraft] = useState<string>();
  if (draft === undefined) {
    return (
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
    );
  }
  async function save(text: string): Promise<void> {
    if (await onSave(item.slot, text)) {
      setDraft(undefined);
    }
  }
  const unchanged = draft.trim() === item.raw.trim();
  return (
    <form
      className="item-editor"
      onSubmit={(event) => {
        event.preventDefault();
        void save(draft);
      }}
    >
      <textarea
        aria-label="Edit item text"
        rows={12}
        value={draft}
        onChange={(event) => {
          setDraft(event.target.value);
        }}
      />
      <div className="form-row">
        <button type="submit" disabled={unchanged || draft.trim() === ""}>
          Save item
        </button>
        <button
          type="button"
          onClick={() => {
            setDraft(undefined);
          }}
        >
          Cancel
        </button>
      </div>
    </form>
  );
}

export { ItemEditor };
