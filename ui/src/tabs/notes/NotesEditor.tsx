// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { TabDrafts } from "../../state/use-tab-drafts";
import { useKeptDraft } from "../../state/use-tab-drafts";

interface NotesEditorProps {
  readonly saved: string;
  /** Keeps the unsaved text when a tab switch unmounts the editor. */
  readonly draftSlot: TabDrafts["notes"];
  /** Build generation and saved notes. A draft of another scope is stale. */
  readonly draftScope: string;
  readonly onSave: (notes: string) => Promise<boolean>;
}

/** Text area with a Save button. The parent sets a new `key` when the saved notes change. */
function NotesEditor({ saved, draftSlot, draftScope, onSave }: NotesEditorProps): JSX.Element {
  const [draft, setDraft] = useKeptDraft({
    initial: () => saved,
    isSaved: (next) => next === saved,
    scope: draftScope,
    slot: draftSlot,
  });
  const dirty = draft !== saved;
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
      <div className="form-row">
        <button type="submit" disabled={!dirty}>
          Save notes
        </button>
        {dirty && (
          <span className="badge warn" role="status">
            Unsaved draft
          </span>
        )}
      </div>
    </form>
  );
}

export { NotesEditor };
