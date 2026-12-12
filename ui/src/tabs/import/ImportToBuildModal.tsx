import type { JSX } from "react";
import { Modal } from "../../header/modals/Modal";

interface ImportToBuildModalProps {
  readonly onImport: () => void;
  readonly onClose: () => void;
}

/** The warning of upstream before an import replaces the data of the build. */
function ImportToBuildModal({ onImport, onClose }: ImportToBuildModalProps): JSX.Element {
  return (
    <Modal title="Build Import" onClose={onClose}>
      <p>
        <strong>Warning:</strong> Importing to the current build will erase ALL existing data for
        this build.
      </p>
      <div className="modal-actions">
        <button type="button" onClick={onImport}>
          Import
        </button>
        <button type="button" onClick={onClose}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { ImportToBuildModal };
