// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { NamedSetSummary } from "../../../backend/types";

interface SetSelectProps {
  readonly label: string;
  readonly title: string;
  readonly sets: readonly NamedSetSummary[];
  readonly value: number;
  readonly onChange: (id: number) => void;
}

/** A list of the sets of one kind. */
function SetSelect({ label, title, sets, value, onChange }: SetSelectProps): JSX.Element {
  return (
    <label title={title}>
      {label}
      <select
        value={value}
        onChange={(event) => {
          onChange(Number(event.target.value));
        }}
      >
        {sets.map((set) => (
          <option key={set.id} value={set.id}>
            {set.title}
          </option>
        ))}
      </select>
    </label>
  );
}

export { SetSelect };
