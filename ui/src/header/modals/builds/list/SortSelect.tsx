// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { SORT_LABELS, SORT_MODES } from "../list-rules";
import type { JSX } from "react";
import type { SortMode } from "../list-rules";

interface SortSelectProps {
  readonly sort: SortMode;
  readonly onChange: (sort: SortMode) => void;
}

/** The sort drop-down of upstream `BuildList.lua`. */
function SortSelect({ sort, onChange }: SortSelectProps): JSX.Element {
  return (
    <select
      aria-label="Sort builds"
      value={sort}
      onChange={(event) => {
        const next = SORT_MODES.find((mode) => mode === event.target.value);
        if (next !== undefined) {
          onChange(next);
        }
      }}
    >
      {SORT_MODES.map((mode) => (
        <option key={mode} value={mode}>
          {SORT_LABELS[mode]}
        </option>
      ))}
    </select>
  );
}

export { SortSelect };
