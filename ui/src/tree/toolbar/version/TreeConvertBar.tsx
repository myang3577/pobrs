// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import type { TreeVersions } from "../../../backend/types";
import { WARNING } from "./ConvertVersionModal";
import { useState } from "react";

interface TreeConvertBarProps {
  readonly versions: TreeVersions;
  /** Converts the active spec to `version`. With `keepOriginal` the old spec stays. */
  readonly onConvert: (version: string, keepOriginal: boolean) => Promise<boolean>;
  /** Converts each spec of another version to `version`. */
  readonly onConvertAll: (version: string) => void;
  /** Opens the "Tree Converted" message for the version `label`. */
  readonly onConverted: (label: string) => void;
}

/** The display of `version`, or the version when the list does not have it. */
function labelOf(versions: TreeVersions, version: string): string {
  return versions.options.find((option) => option.version === version)?.label ?? version;
}

/**
 * The bar of upstream `TreeTab` above the tree bar while the active spec uses an older tree, and
 * its "Convert all to Version X" popup.
 */
function TreeConvertBar({
  versions,
  onConvert,
  onConvertAll,
  onConverted,
}: TreeConvertBarProps): JSX.Element {
  const [confirmAll, setConfirmAll] = useState(false);
  const { target } = versions;
  const label = labelOf(versions, target);
  function close(): void {
    setConfirmAll(false);
  }
  async function convertToTarget(): Promise<void> {
    if (await onConvert(target, true)) {
      onConverted(label);
    }
  }
  return (
    <>
      {versions.active !== target && (
        <div className="tree-toolbar" role="group" aria-label="Older tree version">
          <span>
            This is an older tree version, which may not be fully compatible with the current game
            version.
          </span>
          <button
            type="button"
            onClick={() => {
              void convertToTarget();
            }}
          >
            Convert to {label}
          </button>
          <button
            type="button"
            onClick={() => {
              setConfirmAll(true);
            }}
          >
            Convert all trees to {label}
          </button>
        </div>
      )}
      {confirmAll && (
        <Modal title={`Convert all to Version ${label}`} onClose={close} closeButton={false}>
          <p>{WARNING}</p>
          <p>
            Convert will replace all trees that are not Version {label}.
            <br />
            This action cannot be undone.
          </p>
          <div className="modal-actions">
            <button
              type="button"
              onClick={() => {
                onConvertAll(target);
                close();
              }}
            >
              Convert
            </button>
            <button type="button" onClick={close}>
              Cancel
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}

export { TreeConvertBar };
