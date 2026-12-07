// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";

interface ConsumableToggleProps {
  readonly slot: string;
  readonly active: boolean;
  readonly onToggle: (slot: string) => Promise<boolean>;
}

/**
 * Active checkbox on an equipped flask or charm cell of the paper doll, like PoB's slot
 * checkboxes. A click toggles the item and does not select the slot.
 */
function ConsumableToggle({ slot, active, onToggle }: ConsumableToggleProps): JSX.Element {
  return (
    <input
      type="checkbox"
      className="doll-active-toggle"
      checked={active}
      title="Active"
      aria-label={`Activate ${slot}`}
      onClick={(event) => {
        event.stopPropagation();
      }}
      onChange={() => {
        void onToggle(slot);
      }}
    />
  );
}

export { ConsumableToggle };
