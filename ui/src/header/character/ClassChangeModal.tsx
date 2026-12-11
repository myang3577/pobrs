// Inline click wrappers avoid leaking DOM events into callbacks.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// The flow holds callbacks, which are mutable types that the rule rejects.

import type { ClassChangeFlow } from "./use-class-change";
import type { JSX } from "react";
import { Modal } from "../modals/Modal";

/** Asks what happens to the allocated nodes when the class changes. */
function ClassChangeModal({ flow }: { readonly flow: ClassChangeFlow }): JSX.Element | undefined {
  if (flow.pending === undefined) {
    return undefined;
  }
  const { className } = flow.pending;
  return (
    <Modal title="Class Change" onClose={flow.handleCancel}>
      <p>
        Changing class to {className} will reset your passive tree. This can be avoided by
        connecting one of the {className} starting nodes to your tree.
      </p>
      <div className="modal-actions">
        <button
          type="button"
          className="danger"
          onClick={() => {
            flow.confirm(false);
          }}
        >
          Continue
        </button>
        <button
          type="button"
          onClick={() => {
            flow.confirm(true);
          }}
        >
          Connect Path
        </button>
        <button
          type="button"
          onClick={() => {
            flow.handleCancel();
          }}
        >
          Cancel
        </button>
      </div>
    </Modal>
  );
}

export { ClassChangeModal };
