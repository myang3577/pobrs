// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { useState } from "react";

interface SetRenameFormProps {
  readonly label: string;
  readonly initialTitle: string;
  readonly onSubmit: (title: string) => Promise<boolean>;
  readonly onCancel: () => void;
}

/** Inline form for renaming the active tree spec or build set. */
function SetRenameForm({
  label,
  initialTitle,
  onSubmit,
  onCancel,
}: SetRenameFormProps): JSX.Element {
  const [draft, setDraft] = useState(initialTitle);

  async function save(): Promise<void> {
    const ok = await onSubmit(draft);
    if (ok) {
      onCancel();
    }
  }

  return (
    <form
      className="set-rename-form"
      onSubmit={(event) => {
        event.preventDefault();
        void save();
      }}
    >
      <input
        type="text"
        aria-label={`New title for ${label}`}
        value={draft}
        onChange={(event) => {
          setDraft(event.target.value);
        }}
        onKeyDown={(event) => {
          if (event.key === "Escape") {
            onCancel();
          }
        }}
      />
      <button type="submit">Save</button>
      <button type="button" onClick={onCancel}>
        Cancel
      </button>
    </form>
  );
}

export { SetRenameForm };
