// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";

interface AllocateActionsProps<Choice> {
  /** The choice of the drop-down. Allocate is disabled without one. */
  readonly selected: Choice | undefined;
  readonly onAllocate: (choice: Choice) => void;
  readonly onCancel: () => void;
}

/** The Allocate and Cancel buttons of the upstream `PoE` 2 choice popups. */
function AllocateActions<Choice>({
  selected,
  onAllocate,
  onCancel,
}: AllocateActionsProps<Choice>): JSX.Element {
  return (
    <div className="modal-actions">
      <button
        type="button"
        disabled={selected === undefined}
        onClick={() => {
          if (selected !== undefined) {
            onAllocate(selected);
          }
        }}
      >
        Allocate
      </button>
      <button
        type="button"
        onClick={() => {
          onCancel();
        }}
      >
        Cancel
      </button>
    </div>
  );
}

export { AllocateActions };
