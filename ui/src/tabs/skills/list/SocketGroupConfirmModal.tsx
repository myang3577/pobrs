// Confirmation and message popups of the Socket Groups list (`SkillListControl.lua:46, 173, 185`).

import { useCallback, useState } from "react";
import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";

type SocketGroupModalState =
  | { readonly kind: "cannot-delete" }
  | { readonly kind: "delete-all" }
  | { readonly kind: "delete-one"; readonly index: number; readonly label: string };

interface SocketGroupConfirmModalProps {
  readonly modal: SocketGroupModalState;
  readonly onClose: () => void;
  readonly onConfirmDeleteAll: () => Promise<void>;
  readonly onConfirmDeleteOne: (index: number) => Promise<void>;
}

function modalTitle(modal: SocketGroupModalState): string {
  if (modal.kind === "delete-all") {
    return "Delete All";
  }
  return "Delete Socket Group";
}

function modalMessage(modal: SocketGroupModalState): string {
  if (modal.kind === "delete-all") {
    return "Are you sure you want to delete all socket groups in this build?";
  }
  if (modal.kind === "delete-one") {
    return `Are you sure you want to delete '${modal.label}'?`;
  }
  return "This socket group cannot be deleted as it is created by an equipped item.";
}

function SocketGroupConfirmModal({
  modal,
  onClose,
  onConfirmDeleteAll,
  onConfirmDeleteOne,
}: SocketGroupConfirmModalProps): JSX.Element {
  const [pending, setPending] = useState(false);

  const handleConfirm = useCallback(() => {
    async function run(): Promise<void> {
      setPending(true);
      try {
        if (modal.kind === "delete-all") {
          await onConfirmDeleteAll();
        } else if (modal.kind === "delete-one") {
          await onConfirmDeleteOne(modal.index);
        }
        onClose();
      } finally {
        setPending(false);
      }
    }
    void run();
  }, [modal, onClose, onConfirmDeleteAll, onConfirmDeleteOne]);

  return (
    <Modal title={modalTitle(modal)} onClose={onClose} closeButton={false}>
      <div className="socket-group-modal">
        <p>{modalMessage(modal)}</p>
        <div className="modal-actions">
          {modal.kind === "cannot-delete" && (
            <button type="button" onClick={onClose}>
              OK
            </button>
          )}
          {modal.kind !== "cannot-delete" && (
            <>
              <button type="button" disabled={pending} onClick={handleConfirm}>
                Delete
              </button>
              <button type="button" onClick={onClose}>
                Cancel
              </button>
            </>
          )}
        </div>
      </div>
    </Modal>
  );
}

export { SocketGroupConfirmModal };
export type { SocketGroupModalState };
