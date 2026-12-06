import type { JSX } from "react";

interface SavedBuildDeleteButtonsProps {
  readonly name: string;
  readonly busy: boolean;
  readonly confirming: boolean;
  readonly onRequest: () => void;
  readonly onConfirm: () => void;
  readonly onCancel: () => void;
}

/** Delete button of a saved build, and the Confirm delete and Cancel buttons after it. */
function SavedBuildDeleteButtons({
  name,
  busy,
  confirming,
  onRequest,
  onConfirm,
  onCancel,
}: SavedBuildDeleteButtonsProps): JSX.Element {
  if (!confirming) {
    return (
      <button type="button" aria-label={`Delete ${name}`} disabled={busy} onClick={onRequest}>
        Delete
      </button>
    );
  }
  return (
    <>
      <button
        type="button"
        aria-label={`Confirm delete ${name}`}
        disabled={busy}
        onClick={onConfirm}
      >
        Confirm delete
      </button>
      <button type="button" aria-label={`Cancel delete ${name}`} onClick={onCancel}>
        Cancel
      </button>
    </>
  );
}

export { SavedBuildDeleteButtons };
