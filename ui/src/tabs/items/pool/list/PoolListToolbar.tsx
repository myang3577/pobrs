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
  /** IDs of all items of the build. */
  readonly allIds: readonly number[];
  /** IDs of the items that no item set or tree jewel socket uses. */
  readonly unusedIds: readonly number[];
  readonly canEdit: boolean;
  readonly onSortChange: (sort: PoolSort) => void;
  readonly onDelete: (ids: readonly number[]) => void;
}

function parsePoolSort(value: string): PoolSort {
  return POOL_SORT_OPTIONS.find((option) => option.id === value)?.id ?? "default";
}

/** Sort selector and delete actions of the item pool, like PoB's item list controls. */
function PoolListToolbar({
  sort,
  allIds,
  unusedIds,
  canEdit,
  onSortChange,
  onDelete,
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
        key={`unused ${unusedIds.join(",")}`}
        label={`Delete Unused (${unusedIds.length})`}
        confirmLabel="Confirm Delete?"
        disabled={!canEdit || unusedIds.length === NONE}
        onConfirm={() => {
          onDelete(unusedIds);
        }}
      />
      <ConfirmButton
        key={`all ${allIds.join(",")}`}
        label={`Delete All (${allIds.length})`}
        confirmLabel="Delete all items in this build?"
        disabled={!canEdit || allIds.length === NONE}
        onConfirm={() => {
          onDelete(allIds);
        }}
      />
    </div>
  );
}

export { PoolListToolbar };
