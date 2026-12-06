// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CopyButton } from "../CopyButton";
import type { ExportedBuild } from "../../backend/types";
import type { JSX } from "react";
import { Modal } from "./Modal";

interface ExportModalProps {
  readonly exported: ExportedBuild;
  readonly onClose: () => void;
}

/** Modal with the share code and the XML of the exported build, each with a copy button. */
function ExportModal({ exported, onClose }: ExportModalProps): JSX.Element {
  return (
    <Modal title="Export build" onClose={onClose}>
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
    </Modal>
  );
}

export { ExportModal };
