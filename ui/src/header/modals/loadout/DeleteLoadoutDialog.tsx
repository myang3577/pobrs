// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import { Modal } from "../Modal";

interface DeleteLoadoutDialogProps {
  readonly loadoutName: string;
  readonly busy: boolean;
  readonly error: string | undefined;
  readonly onConfirm: () => Promise<void>;
  readonly onCancel: () => void;
}

/** Confirmation popup before deleting a loadout (`Delete Loadout`). */
function DeleteLoadoutDialog({
  loadoutName,
  busy,
  error,
  onConfirm,
  onCancel,
}: DeleteLoadoutDialogProps): JSX.Element {
  return (
    <Modal title="Delete Loadout" onClose={onCancel}>
      <p>Are you sure you want to delete &apos;{loadoutName}&apos;?</p>
      {error !== undefined && (
        <p role="alert" className="banner error">
          {error}
        </p>
      )}
      <div className="modal-actions">
        <button
          type="button"
          disabled={busy}
          onClick={() => {
            void onConfirm();
          }}
        >
          Delete
        </button>
        <button type="button" disabled={busy} onClick={onCancel}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { DeleteLoadoutDialog };
