// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { FinderRow } from "../options/FinderRow";
import type { JSX } from "react";

/** The number of the digits of `text`, or `undefined` without digits. */
function digitsOf(text: string): number | undefined {
  const digits = text.replaceAll(/\D/gu, "");
  if (digits === "") {
    return undefined;
  }
  return Number(digits);
}

/**
 * `Total Minimum Weight:`: seeds with a lower total weight are left out. Like upstream's `%D`
 * filter, the box takes only digits; an empty box keeps every seed.
 */
function TotalMinimumWeightRow({
  value,
  onChange,
}: {
  readonly value: number | undefined;
  readonly onChange: (value: number | undefined) => void;
}): JSX.Element {
  return (
    <FinderRow
      label="Total Minimum Weight:"
      title="Optional: Only show results where total weight meets or exceeds this value."
    >
      {(id) => (
        <input
          id={id}
          type="text"
          inputMode="numeric"
          value={value ?? ""}
          onChange={(event) => {
            onChange(digitsOf(event.currentTarget.value));
          }}
        />
      )}
    </FinderRow>
  );
}

export { TotalMinimumWeightRow };
