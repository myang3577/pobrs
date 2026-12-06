// Inline click wrappers avoid leaking DOM events into zero-arg callbacks.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import { Modal } from "./Modal";

interface DiscardChangesModalProps {
  /** Active saved build name, or `null` when untitled. */
  readonly activeBuildName: string | null;
  readonly onConfirm: () => void;
  readonly onCancel: () => void;
}

/** Confirmation dialog shown before discarding unsaved build edits. */
function DiscardChangesModal({
  activeBuildName,
  onConfirm,
  onCancel,
}: DiscardChangesModalProps): JSX.Element {
  const label = activeBuildName ?? "Untitled";
  return (
    <Modal title="Discard unsaved changes?" onClose={onCancel}>
      <p>&ldquo;{label}&rdquo; has unsaved changes. Discard them and continue?</p>
      <div className="modal-actions">
        <button
          type="button"
          className="danger"
          onClick={() => {
            onConfirm();
          }}
        >
          Discard changes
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

export { DiscardChangesModal };
