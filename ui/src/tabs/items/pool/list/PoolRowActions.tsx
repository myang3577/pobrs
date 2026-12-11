// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game } from "../../../../backend/types";
import { CopyButton } from "../../../../header/CopyButton";
import type { JSX } from "react";
import { rowEquipSlots } from "../pool-slot";

const EMPTY_LENGTH = 0;

interface PoolRowActionsProps {
  readonly item: BuildItemView;
  readonly game: Game;
  readonly slots: readonly string[];
  /** Jewel sockets of the equipped gear, offered for jewels. */
  readonly socketSlots: readonly string[];
  readonly canEdit: boolean;
  readonly confirming: boolean;
  readonly onEdit: (itemId: number) => void;
  readonly onEquipToSlot?: ((itemId: number, slot: string) => void) | undefined;
  readonly onDuplicate?: ((itemId: number) => void) | undefined;
  /** Adds a copy of the item to the items that all builds share. */
  readonly onShare?: ((itemId: number) => void) | undefined;
  readonly onRequestDelete: (item: BuildItemView) => void;
  readonly onConfirmDelete: (itemId: number) => void;
  readonly onCancelDelete: () => void;
}

function renderShare(
  item: BuildItemView,
  onShare: PoolRowActionsProps["onShare"],
): JSX.Element | undefined {
  if (onShare === undefined) {
    return undefined;
  }
  return (
    <button
      type="button"
      aria-label={`Share ${item.title} with all builds`}
      onClick={() => {
        onShare(item.id);
      }}
    >
      Share
    </button>
  );
}

/** Equip-to-slot, Duplicate, Share, Copy, Edit, and Delete controls for one item pool row. */
function PoolRowActions({
  item,
  game,
  slots,
  socketSlots,
  canEdit,
  confirming,
  onEdit,
  onEquipToSlot,
  onDuplicate,
  onShare,
  onRequestDelete,
  onConfirmDelete,
  onCancelDelete,
}: PoolRowActionsProps): JSX.Element {
  const validSlots = rowEquipSlots(item, game, { slots, socketSlots });
  return (
    <div className="form-row">
      {onEquipToSlot !== undefined && validSlots.length > EMPTY_LENGTH && (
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
      {renderShare(item, onShare)}
      <CopyButton label={`${item.title} item text`} text={item.raw} />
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
