// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView } from "../../../backend/types";
import type { JSX } from "react";

const EMPTY_LENGTH = 0;

interface PoolItemRowProps {
  readonly item: BuildItemView;
  readonly canEdit: boolean;
  readonly confirming: boolean;
  readonly socketedIds: ReadonlySet<number>;
  readonly onEdit: (itemId: number) => void;
  readonly onRequestDelete: (item: BuildItemView) => void;
  readonly onConfirmDelete: (itemId: number) => void;
  readonly onCancelDelete: () => void;
}

function statusLabelOf(item: BuildItemView, socketedIds: ReadonlySet<number>): string {
  if (item.equipped_slot !== null) {
    return `Equipped: ${item.equipped_slot}`;
  }
  if (socketedIds.has(item.id)) {
    return "Socketed";
  }
  if (item.used_in_sets.length > EMPTY_LENGTH) {
    return `In Set ${item.used_in_sets.join(", ")}`;
  }
  return "Unequipped";
}

function setsBadgeOf(item: BuildItemView): string | undefined {
  if (item.equipped_slot !== null && item.used_in_sets.length > EMPTY_LENGTH) {
    return `Sets: ${item.used_in_sets.join(", ")}`;
  }
  return undefined;
}

/** One item or jewel row in the item pool with status badges and inline delete confirmation. */
function PoolItemRow({
  item,
  canEdit,
  confirming,
  socketedIds,
  onEdit,
  onRequestDelete,
  onConfirmDelete,
  onCancelDelete,
}: PoolItemRowProps): JSX.Element {
  const setsBadge = setsBadgeOf(item);
  return (
    <li className="item-pool-row">
      <div className="item-pool-info">
        <strong>{item.title}</strong>
        <span className="item-pool-badge">{statusLabelOf(item, socketedIds)}</span>
        {setsBadge !== undefined && <span className="item-pool-badge">{setsBadge}</span>}
        {item.is_jewel && <span className="item-pool-badge">Jewel</span>}
      </div>
      <div className="form-row">
        <button
          type="button"
          disabled={!canEdit}
          aria-label={`Edit ${item.title}`}
          onClick={() => {
            onEdit(item.id);
          }}
        >
          Edit
        </button>
        {confirming && (
          <>
            <button
              type="button"
              disabled={!canEdit}
              aria-label={`Confirm delete ${item.title}`}
              onClick={() => {
                onConfirmDelete(item.id);
              }}
            >
              Confirm delete
            </button>
            <button type="button" onClick={onCancelDelete}>
              Cancel
            </button>
          </>
        )}
        {!confirming && (
          <button
            type="button"
            disabled={!canEdit}
            aria-label={`Delete ${item.title}`}
            onClick={() => {
              onRequestDelete(item);
            }}
          >
            Delete
          </button>
        )}
      </div>
    </li>
  );
}

export { PoolItemRow };
