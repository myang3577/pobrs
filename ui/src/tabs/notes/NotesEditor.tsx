// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { useState } from "react";

interface NotesEditorProps {
  readonly saved: string;
  readonly onSave: (notes: string) => Promise<boolean>;
}

/** Text area with a Save button. The parent sets a new `key` when the saved notes change. */
function NotesEditor({ saved, onSave }: NotesEditorProps): JSX.Element {
  const [draft, setDraft] = useState(saved);
  return (
    <form
      onSubmit={(event) => {
        event.preventDefault();
        void onSave(draft);
      }}
    >
      <label>
        Build notes
        <textarea
          rows={16}
          value={draft}
          onChange={(event) => {
            setDraft(event.target.value);
          }}
        />
      </label>
      <button type="submit" disabled={draft === saved}>
        Save notes
      </button>
    </form>
  );
}

export { NotesEditor };
