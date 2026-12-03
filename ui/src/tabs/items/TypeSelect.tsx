// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";

interface TypeSelectProps {
  readonly label: string;
  readonly types: readonly string[];
  readonly value: string;
  readonly onChange: (itemType: string) => void;
}

/** Drop-down that filters a picker by item type. An empty value means all types. */
function TypeSelect({ label, types, value, onChange }: TypeSelectProps): JSX.Element {
  return (
    <select
      aria-label={label}
      value={value}
      onChange={(event) => {
        onChange(event.target.value);
      }}
    >
      <option value="">All types</option>
      {types.map((entry) => (
        <option key={entry} value={entry}>
          {entry}
        </option>
      ))}
    </select>
  );
}

export { TypeSelect };
