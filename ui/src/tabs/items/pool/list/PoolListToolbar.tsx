// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { ConfirmButton } from "../../../../shared/ConfirmButton";
import type { JSX } from "react";
import { POOL_SORT_OPTIONS } from "./pool-order";
import type { PoolSort } from "./pool-order";

const NONE = 0;

interface PoolListToolbarProps {
  readonly sort: PoolSort;
  /** Resets any armed delete confirmation when the unused item list changes. */
  readonly confirmKey: string;
  /** Number of pool items that no item set or tree jewel socket uses. */
  readonly unusedCount: number;
  readonly canEdit: boolean;
  readonly onSortChange: (sort: PoolSort) => void;
  readonly onDeleteUnused: () => void;
}

function parsePoolSort(value: string): PoolSort {
  return POOL_SORT_OPTIONS.find((option) => option.id === value)?.id ?? "default";
}

/** Sort selector and `Delete Unused` action of the item pool, like PoB's item list controls. */
function PoolListToolbar({
  sort,
  confirmKey,
  unusedCount,
  canEdit,
  onSortChange,
  onDeleteUnused,
}: PoolListToolbarProps): JSX.Element {
  return (
    <div className="form-row item-pool-toolbar">
      <select
        aria-label="Sort item pool"
        value={sort}
        onChange={(event) => {
          onSortChange(parsePoolSort(event.target.value));
        }}
      >
        {POOL_SORT_OPTIONS.map((option) => (
          <option key={option.id} value={option.id}>
            {option.label}
          </option>
        ))}
      </select>
      <ConfirmButton
        key={confirmKey}
        label={`Delete Unused (${unusedCount})`}
        confirmLabel="Confirm Delete?"
        disabled={!canEdit || unusedCount === NONE}
        onConfirm={onDeleteUnused}
      />
    </div>
  );
}

export { PoolListToolbar };
