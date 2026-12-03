// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";

interface SlotSelectProps {
  readonly slots: readonly string[];
  readonly value: string;
  readonly disabled: boolean;
  readonly onChange: (slot: string) => void;
}

/** The equipment slot to equip an item into. */
function SlotSelect({ slots, value, disabled, onChange }: SlotSelectProps): JSX.Element {
  return (
    <label>
      Slot
      <select
        aria-label="Item slot"
        value={value}
        disabled={disabled}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      >
        {slots.map((entry) => (
          <option key={entry} value={entry}>
            {entry}
          </option>
        ))}
      </select>
    </label>
  );
}

export { SlotSelect };
