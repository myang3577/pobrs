// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView } from "../../../backend/types";
import type { JSX } from "react";
import { PoolRowActions } from "./PoolRowActions";
import type { PoolRowActionsProps } from "./PoolRowActions";
import { PreviewButton } from "../card/PreviewButton";

const EMPTY_LENGTH = 0;

interface PoolItemRowProps extends PoolRowActionsProps {
  readonly socketedIds: ReadonlySet<number>;
  readonly onHover?: ((item: BuildItemView) => void) | undefined;
  readonly onHoverEnd?: (() => void) | undefined;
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

/** One item or jewel row in the pool with equip, duplicate, hover preview, and delete actions. */
function PoolItemRow({
  item,
  slots,
  abyssalSlots,
  canEdit,
  confirming,
  socketedIds,
  onHover,
  onHoverEnd,
  onEdit,
  onEquipToSlot,
  onDuplicate,
  onRequestDelete,
  onConfirmDelete,
  onCancelDelete,
}: PoolItemRowProps): JSX.Element {
  const setsBadge = setsBadgeOf(item);
  return (
    <li className="item-pool-row">
      <div className="item-pool-info">
        <PreviewButton
          label={item.title}
          copyText={item.raw}
          onPick={() => {
            if (canEdit) {
              onEdit(item.id);
            }
          }}
          onPreview={() => {
            onHover?.(item);
          }}
          onPreviewEnd={onHoverEnd}
        />
        <span className="item-pool-badge">{statusLabelOf(item, socketedIds)}</span>
        {setsBadge !== undefined && <span className="item-pool-badge">{setsBadge}</span>}
        {item.is_jewel && <span className="item-pool-badge">Jewel</span>}
      </div>
      <PoolRowActions
        item={item}
        slots={slots}
        abyssalSlots={abyssalSlots}
        canEdit={canEdit}
        confirming={confirming}
        onEdit={onEdit}
        onEquipToSlot={onEquipToSlot}
        onDuplicate={onDuplicate}
        onRequestDelete={onRequestDelete}
        onConfirmDelete={onConfirmDelete}
        onCancelDelete={onCancelDelete}
      />
    </li>
  );
}

export { PoolItemRow };
