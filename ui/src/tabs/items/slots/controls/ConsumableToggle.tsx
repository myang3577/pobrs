// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";

interface ConsumableToggleProps {
  readonly slot: string;
  /** Whether the item of the slot is active, or `undefined` for an empty slot. */
  readonly active: boolean | undefined;
  readonly onToggle: (slot: string) => Promise<boolean>;
}

/** Upstream's tooltip of the check box of a flask or charm slot. */
function activationTooltip(slot: string): string {
  if (slot.startsWith("Charm ")) {
    return "Activate this charm.";
  }
  return "Activate this flask.";
}

/** The check box left of a flask or charm slot (`ItemSlotControl.lua`), disabled when empty. */
function ConsumableToggle({ slot, active, onToggle }: ConsumableToggleProps): JSX.Element {
  return (
    <span className="slot-activation" title={activationTooltip(slot)}>
      <input
        type="checkbox"
        checked={active ?? false}
        disabled={active === undefined}
        aria-label={`Activate ${slot}`}
        onChange={() => {
          void onToggle(slot);
        }}
      />
    </span>
  );
}

export { ConsumableToggle };
