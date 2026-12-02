// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CopyButton } from "./CopyButton";
import type { ExportedBuild } from "../backend/types";
import type { JSX } from "react";
import { useEffect } from "react";

interface ExportModalProps {
  readonly exported: ExportedBuild;
  readonly onClose: () => void;
}

/** Modal with the share code and the XML of the exported build, each with a copy button. */
function ExportModal({ exported, onClose }: ExportModalProps): JSX.Element {
  useEffect(() => {
    function onKeyDown(event: KeyboardEvent): void {
      if (event.key === "Escape") {
        onClose();
      }
    }
    document.addEventListener("keydown", onKeyDown);
    return (): void => {
      document.removeEventListener("keydown", onKeyDown);
    };
  }, [onClose]);

  return (
    <div className="modal-backdrop">
      <div role="dialog" aria-modal="true" aria-label="Export build" className="modal">
        <div className="modal-head">
          <h2>Export build</h2>
          <button type="button" onClick={onClose}>
            Close
          </button>
        </div>
        <div className="copy-row">
          <strong>Share code</strong>
          <CopyButton label="share code" text={exported.share_code} />
        </div>
        <textarea
          readOnly
          rows={5}
          aria-label="Share code"
          value={exported.share_code}
          onFocus={(event) => {
            event.target.select();
          }}
        />
        <details>
          <summary>Build XML</summary>
          <div className="copy-row">
            <CopyButton label="build XML" text={exported.xml} />
          </div>
          <textarea readOnly rows={12} aria-label="Build XML" value={exported.xml} />
        </details>
      </div>
    </div>
  );
}

export { ExportModal };
