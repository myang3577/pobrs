// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { SortKey, SortState } from "./calc-rows";
import type { JSX } from "react";

interface SortHeaderProps {
  readonly label: string;
  readonly column: SortKey;
  readonly sort: SortState;
  readonly onSort: (key: SortKey) => void;
}

function ariaSort(sort: SortState, column: SortKey): "ascending" | "descending" | "none" {
  if (sort.key !== column) {
    return "none";
  }
  if (sort.descending) {
    return "descending";
  }
  return "ascending";
}

/** Sortable table column header. */
function SortHeader({ label, column, sort, onSort }: SortHeaderProps): JSX.Element {
  return (
    <th scope="col" aria-sort={ariaSort(sort, column)}>
      <button
        type="button"
        onClick={() => {
          onSort(column);
        }}
      >
        {label}
      </button>
    </th>
  );
}

export { SortHeader };
