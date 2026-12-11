// Inline click wrappers avoid leaking DOM events into zero-arg callbacks.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import { Modal } from "./Modal";

interface UnsavedChangesModalProps {
  /** Active saved build name, or `null` when untitled. */
  readonly activeBuildName: string | null;
  /** Whether a save runs. */
  readonly busy: boolean;
  readonly onSave: () => void;
  readonly onDiscard: () => void;
  readonly onCancel: () => void;
}

/** The question before an action that replaces a build with unsaved changes, as in upstream. */
function UnsavedChangesModal({
  activeBuildName,
  busy,
  onSave,
  onDiscard,
  onCancel,
}: UnsavedChangesModalProps): JSX.Element {
  const label = activeBuildName ?? "Untitled";
  return (
    <Modal title="Save changes" onClose={onCancel}>
      <p>&ldquo;{label}&rdquo; has unsaved changes. Do you want to save them?</p>
      <div className="modal-actions">
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            onSave();
          }}
        >
          Save
        </button>
        <button
          type="button"
          className="danger"
          disabled={busy}
          onClick={() => {
            onDiscard();
          }}
        >
          Don&apos;t Save
        </button>
        <button
          type="button"
          onClick={() => {
            onCancel();
          }}
        >
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { UnsavedChangesModal };
