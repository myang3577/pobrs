// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView } from "../../../backend/types";
import type { JSX } from "react";

const EMPTY_LENGTH = 0;

interface PoolRowActionsProps {
  readonly item: BuildItemView;
  readonly slots: readonly string[];
  readonly canEdit: boolean;
  readonly confirming: boolean;
  readonly onEdit: (itemId: number) => void;
  readonly onEquipToSlot?: ((itemId: number, slot: string) => void) | undefined;
  readonly onDuplicate?: ((itemId: number) => void) | undefined;
  readonly onRequestDelete: (item: BuildItemView) => void;
  readonly onConfirmDelete: (itemId: number) => void;
  readonly onCancelDelete: () => void;
}

/** Equip-to-slot, Duplicate, Edit, and Delete controls for one item pool row. */
function PoolRowActions({
  item,
  slots,
  canEdit,
  confirming,
  onEdit,
  onEquipToSlot,
  onDuplicate,
  onRequestDelete,
  onConfirmDelete,
  onCancelDelete,
}: PoolRowActionsProps): JSX.Element {
  const validSlots = item.compatible_slots.filter((slot) => slots.includes(slot));
  return (
    <div className="form-row">
      {onEquipToSlot !== undefined && !item.is_jewel && validSlots.length > EMPTY_LENGTH && (
        <select
          aria-label={`Equip ${item.title} to slot`}
          value=""
          disabled={!canEdit}
          onChange={(event) => {
            if (event.target.value !== "") {
              onEquipToSlot(item.id, event.target.value);
            }
          }}
        >
          <option value="">Equip to…</option>
          {validSlots.map((slot) => (
            <option key={slot} value={slot}>
              {slot}
            </option>
          ))}
        </select>
      )}
      {onDuplicate !== undefined && (
        <button
          type="button"
          disabled={!canEdit}
          aria-label={`Duplicate ${item.title}`}
          onClick={() => {
            onDuplicate(item.id);
          }}
        >
          Duplicate
        </button>
      )}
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
  );
}

export { PoolRowActions };
export type { PoolRowActionsProps };
