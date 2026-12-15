// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { JSX } from "react";
import { LoadoutSelect } from "./LoadoutSelect";
import type { SetNames } from "./set-names";

const NONE = 0;

interface PoolListToolbarProps {
  /** The loadout whose items the list shows. */
  readonly loadout: string;
  /** The sets and loadouts that the loadout filter lists. */
  readonly sets: SetNames;
  readonly onLoadoutChange: (loadout: string) => void;
  /** Number of items in the build. */
  readonly itemCount: number;
  /** Number of unused items in the build. */
  readonly unusedCount: number;
  /** Whether a row is currently selected. */
  readonly hasSelection: boolean;
  readonly canEdit: boolean;
  readonly onSort: () => void;
  readonly onDeleteUnused: () => void;
  readonly onDeleteAll: () => void;
  readonly onDeleteSelected: () => void;
}

/**
 * Row of controls above the build item list (`ItemListControl.lua:23-84`):
 * loadout drop-down, Sort, Del Unused, Del All, Delete.
 */
function PoolListToolbar({
  loadout,
  sets,
  onLoadoutChange,
  itemCount,
  unusedCount,
  hasSelection,
  canEdit,
  onSort,
  onDeleteUnused,
  onDeleteAll,
  onDeleteSelected,
}: PoolListToolbarProps): JSX.Element {
  return (
    <div className="form-row item-pool-toolbar">
      <LoadoutSelect sets={sets} value={loadout} onChange={onLoadoutChange} />
      <button type="button" disabled={!canEdit || itemCount === NONE} onClick={onSort}>
        Sort
      </button>
      <button type="button" disabled={!canEdit || unusedCount === NONE} onClick={onDeleteUnused}>
        Del Unused
      </button>
      <button type="button" disabled={!canEdit || itemCount === NONE} onClick={onDeleteAll}>
        Del All
      </button>
      <button type="button" disabled={!canEdit || !hasSelection} onClick={onDeleteSelected}>
        Delete
      </button>
    </div>
  );
}

export { PoolListToolbar };
