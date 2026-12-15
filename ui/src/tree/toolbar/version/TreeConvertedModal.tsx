import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";

interface TreeConvertedModalProps {
  /** The label of the version that the spec was converted to. */
  readonly label: string;
  readonly onClose: () => void;
}

/** The "Tree Converted" message of upstream `TreeTab:ConvertToVersion` after "Convert to X". */
function TreeConvertedModal({ label, onClose }: TreeConvertedModalProps): JSX.Element {
  return (
    <Modal title="Tree Converted" onClose={onClose} closeButton={false}>
      <p>
        The tree has been converted to {label}.
        <br />
        Note that some or all of the passives may have been de-allocated due to changes in the tree.
      </p>
      <p>You can switch back to the old tree using the tree selector at the bottom left.</p>
      <div className="modal-actions">
        <button type="button" onClick={onClose}>
          Ok
        </button>
      </div>
    </Modal>
  );
}

export { TreeConvertedModal };
