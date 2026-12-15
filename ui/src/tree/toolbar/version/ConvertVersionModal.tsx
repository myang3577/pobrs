// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import type { TreeVersionOption } from "../../../backend/types";

interface ConvertVersionModalProps {
  /** The version to convert the active spec to. */
  readonly version: TreeVersionOption;
  /** Converts the active spec. With `keepOriginal` the old spec stays. */
  readonly onConvert: (keepOriginal: boolean) => void;
  readonly onCancel: () => void;
}

const WARNING =
  "Warning: some or all of the passives may be de-allocated due to changes in the tree.";

/** The "Convert to Version X" popup of upstream `TreeTab:OpenVersionConvertPopup`. */
function ConvertVersionModal({
  version,
  onConvert,
  onCancel,
}: ConvertVersionModalProps): JSX.Element {
  return (
    <Modal title={`Convert to Version ${version.label}`} onClose={onCancel} closeButton={false}>
      <p>{WARNING}</p>
      <p>
        Convert will replace your current tree.
        <br />
        Copy + Convert will backup your current tree.
      </p>
      <div className="modal-actions">
        <button
          type="button"
          onClick={() => {
            onConvert(false);
          }}
        >
          Convert
        </button>
        <button
          type="button"
          onClick={() => {
            onConvert(true);
          }}
        >
          Copy + Convert
        </button>
        <button type="button" onClick={onCancel}>
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { ConvertVersionModal, WARNING };
