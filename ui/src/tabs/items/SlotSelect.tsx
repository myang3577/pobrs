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
  readonly label?: string;
  readonly ariaLabel?: string;
  readonly className?: string;
  /** When set, prepends an empty-value option with this label (for example `"None"`). */
  readonly emptyLabel?: string;
}

/** Equipment slot selector shared by item and skill group forms. */
function SlotSelect({
  slots,
  value,
  disabled,
  onChange,
  label = "Slot",
  ariaLabel = "Item slot",
  className,
  emptyLabel,
}: SlotSelectProps): JSX.Element {
  return (
    <label className={className}>
      {label}{" "}
      <select
        aria-label={ariaLabel}
        value={value}
        disabled={disabled}
        onChange={(event) => {
          onChange(event.target.value);
        }}
      >
        {emptyLabel !== undefined && <option value="">{emptyLabel}</option>}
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
