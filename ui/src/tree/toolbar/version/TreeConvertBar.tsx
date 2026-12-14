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
}

type Popup = "convert-all" | "converted" | undefined;

/** The display of `version`, or the version when the list does not have it. */
function labelOf(versions: TreeVersions, version: string): string {
  return versions.options.find((option) => option.version === version)?.label ?? version;
}

/**
 * The bar of upstream `TreeTab` above the tree bar while the active spec uses an older tree, and
 * its popups: "Convert all to Version X", and "Tree Converted" after a convert.
 */
function TreeConvertBar({ versions, onConvert, onConvertAll }: TreeConvertBarProps): JSX.Element {
  const [popup, setPopup] = useState<Popup>();
  const { target } = versions;
  const label = labelOf(versions, target);
  function close(): void {
    setPopup(undefined);
  }
  async function convertToTarget(): Promise<void> {
    if (await onConvert(target, true)) {
      setPopup("converted");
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
              setPopup("convert-all");
            }}
          >
            Convert all trees to {label}
          </button>
        </div>
      )}
      {popup === "convert-all" && (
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
      {popup === "converted" && (
        <Modal title="Tree Converted" onClose={close} closeButton={false}>
          <p>
            The tree has been converted to {label}.
            <br />
            Note that some or all of the passives may have been de-allocated due to changes in the
            tree.
          </p>
          <p>You can switch back to the old tree using the tree selector at the bottom left.</p>
          <div className="modal-actions">
            <button type="button" onClick={close}>
              Ok
            </button>
          </div>
        </Modal>
      )}
    </>
  );
}

export { TreeConvertBar };
