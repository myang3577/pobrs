// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ItemEditorTools } from "./ItemEditorTools";
import type { JSX } from "react";

const EDITOR_ROWS = 12;

interface RawItemEditFormProps {
  readonly formLabel: string;
  readonly textareaLabel: string;
  readonly saveLabel: string;
  readonly draft: string;
  readonly unchanged: boolean;
  readonly saving: boolean;
  readonly onDraftChange: (text: string) => void;
  readonly onSubmit: () => void;
  readonly onCancel: () => void;
}

/** Shared raw item text editing form with quality, corrupted, and quick-mod tools. */
function RawItemEditForm({
  formLabel,
  textareaLabel,
  saveLabel,
  draft,
  unchanged,
  saving,
  onDraftChange,
  onSubmit,
  onCancel,
}: RawItemEditFormProps): JSX.Element {
  return (
    <form
      aria-label={formLabel}
      className="item-editor"
      onSubmit={(event) => {
        event.preventDefault();
        onSubmit();
      }}
    >
      <ItemEditorTools text={draft} disabled={saving} onChange={onDraftChange} />
      <textarea
        aria-label={textareaLabel}
        rows={EDITOR_ROWS}
        value={draft}
        disabled={saving}
        onChange={(event) => {
          onDraftChange(event.target.value);
        }}
      />
      <div className="form-row">
        <button type="submit" disabled={saving || unchanged || draft.trim() === ""}>
          {saveLabel}
        </button>
        <button type="button" disabled={saving} onClick={onCancel}>
          Cancel
        </button>
      </div>
    </form>
  );
}

export { RawItemEditForm };
