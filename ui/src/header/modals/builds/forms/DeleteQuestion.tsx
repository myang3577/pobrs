// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import type { ListRow } from "../list-rules";
import { useFocusOnOpen } from "./use-focus-on-open";

interface DeleteQuestionProps {
  readonly row: ListRow;
  readonly busy: boolean;
  readonly onDelete: () => void;
  readonly onCancel: () => void;
}

/** The title and the question of upstream `BuildListControl:DeleteBuild` for a row. */
function questionText(row: ListRow): { readonly title: string; readonly question: string } {
  if (row.kind === "folder") {
    return {
      question: "Are you sure you want to delete the folder and all builds in it:",
      title: "Confirm Folder Delete",
    };
  }
  return { question: "Are you sure you want to delete build:", title: "Confirm Delete" };
}

/** The Confirm Delete popup of upstream. The focus starts on Cancel, so Enter keeps the entry. */
function DeleteQuestion({ row, busy, onDelete, onCancel }: DeleteQuestionProps): JSX.Element {
  const cancelRef = useFocusOnOpen<HTMLButtonElement>();
  const { title, question } = questionText(row);
  return (
    <div role="group" className="builds-entry-form" aria-label={title}>
      <p>
        {question}
        <br />
        {row.path}
        <br />
        This cannot be undone.
      </p>
      <button
        type="button"
        disabled={busy}
        onClick={() => {
          onDelete();
        }}
      >
        Delete
      </button>
      <button
        ref={cancelRef}
        type="button"
        onClick={() => {
          onCancel();
        }}
      >
        Cancel
      </button>
    </div>
  );
}

export { DeleteQuestion };
