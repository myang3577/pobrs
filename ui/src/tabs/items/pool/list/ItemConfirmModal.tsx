// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import { Modal } from "../../../../header/modals/Modal";

interface ItemConfirmModalProps {
  readonly title: string;
  readonly message: string;
  readonly confirmLabel?: string | undefined;
  readonly onConfirm: () => void;
  readonly onClose: () => void;
}

/** Upstream confirmation dialog (`main:OpenConfirmPopup`) for destructive item list actions. */
function ItemConfirmModal({
  title,
  message,
  confirmLabel = "Delete",
  onConfirm,
  onClose,
}: ItemConfirmModalProps): JSX.Element {
  return (
    <Modal title={title} onClose={onClose} closeButton={false}>
      <div className="item-confirm-body">
        <p>{message}</p>
        <div className="modal-actions">
          <button
            type="button"
            onClick={() => {
              onConfirm();
              onClose();
            }}
          >
            {confirmLabel}
          </button>
          <button type="button" onClick={onClose}>
            Cancel
          </button>
        </div>
      </div>
    </Modal>
  );
}

export { ItemConfirmModal };
