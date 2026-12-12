// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, MouseEvent } from "react";
import { allowItemDrop, endItemDrag, startItemDrag, takeDraggedItem } from "./item-drag";
import type { BuildItemView } from "../../../../backend/types";
import type { DraggedItem } from "./item-drag";
import { PoolRowActions } from "./PoolRowActions";
import type { PoolRowActionsProps } from "./PoolRowActions";
import { PreviewButton } from "../../card/PreviewButton";
import type { SetNames } from "./set-names";
import { namesOf } from "./set-names";

const EMPTY_LENGTH = 0;

interface PoolItemRowProps extends PoolRowActionsProps {
  readonly socketedIds: ReadonlySet<number>;
  readonly sets: SetNames;
  /** Slot that Ctrl/Cmd+click on the item equips it into. `undefined` disables quick-equip. */
  readonly quickEquipSlot?: string | undefined;
  readonly onHover?: ((item: BuildItemView) => void) | undefined;
  readonly onHoverEnd?: (() => void) | undefined;
  /** Moves a dropped item before this one. `undefined` while the list order cannot change. */
  readonly onMoveBefore?: ((itemId: number, beforeId: number) => void) | undefined;
}

function statusLabelOf({ item, sets, socketedIds }: PoolItemRowProps): string {
  if (item.equipped_slot !== null) {
    return `Equipped: ${item.equipped_slot}`;
  }
  if (socketedIds.has(item.id)) {
    return "Socketed";
  }
  const usedInSpecs = item.used_in_specs ?? [];
  if (usedInSpecs.length > EMPTY_LENGTH) {
    return `In Spec ${namesOf(sets.tree_specs, usedInSpecs)}`;
  }
  if (item.used_in_sets.length > EMPTY_LENGTH) {
    return `In Set ${namesOf(sets.item_sets, item.used_in_sets)}`;
  }
  return "Unequipped";
}

function setsBadgeOf({ item, sets }: PoolItemRowProps): string | undefined {
  if (item.equipped_slot !== null && item.used_in_sets.length > EMPTY_LENGTH) {
    return `Sets: ${namesOf(sets.item_sets, item.used_in_sets)}`;
  }
  return undefined;
}

function isQuickEquipClick(event: MouseEvent): boolean {
  return (event.ctrlKey || event.metaKey) && !event.altKey && !event.shiftKey;
}

/** The quick-equip slot while the row can equip. */
function enabledQuickEquipSlot(props: PoolItemRowProps): string | undefined {
  if (props.onEquipToSlot === undefined || !props.canEdit) {
    return undefined;
  }
  return props.quickEquipSlot;
}

function quickEquipHint(slot: string | undefined): string | undefined {
  if (slot === undefined) {
    return undefined;
  }
  return `Ctrl+click to quick-equip into ${slot}`;
}

/**
 * One item or jewel row in the pool with equip, Ctrl/Cmd+click quick-equip, duplicate, hover
 * preview, and delete actions.
 */
function PoolItemRow(props: PoolItemRowProps): JSX.Element {
  const { item, slots, canEdit, confirming, onHover, onHoverEnd } = props;
  const { onEdit, onEquipToSlot, onDuplicate, onRequestDelete, onShare } = props;
  const { onConfirmDelete, onCancelDelete, onMoveBefore } = props;
  const setsBadge = setsBadgeOf(props);
  const quickSlot = enabledQuickEquipSlot(props);
  function acceptsMove(dropped: DraggedItem): boolean {
    return onMoveBefore !== undefined && dropped.id !== item.id;
  }
  return (
    // A drag of the row moves or equips the item, as in upstream's list; its buttons stay
    // Keyboard reachable.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <li
      className="item-pool-row"
      draggable={canEdit}
      onDragStart={(event) => {
        startItemDrag(event, { id: item.id, slots: item.compatible_slots });
      }}
      onDragEnd={endItemDrag}
      onDragOver={(event) => {
        allowItemDrop(event, acceptsMove);
      }}
      onDrop={(event) => {
        const dropped = takeDraggedItem(event, acceptsMove);
        if (dropped !== undefined) {
          onMoveBefore?.(dropped.id, item.id);
        }
      }}
    >
      <div
        className="item-pool-info"
        title={quickEquipHint(quickSlot)}
        onClickCapture={(event) => {
          // A Ctrl/Cmd+click equips the item instead of opening the editor.
          if (quickSlot !== undefined && isQuickEquipClick(event)) {
            event.preventDefault();
            event.stopPropagation();
            onEquipToSlot?.(item.id, quickSlot);
          }
        }}
      >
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
        <span className="item-pool-badge">{statusLabelOf(props)}</span>
        {setsBadge !== undefined && <span className="item-pool-badge">{setsBadge}</span>}
        {item.is_jewel && <span className="item-pool-badge">Jewel</span>}
      </div>
      <PoolRowActions
        item={item}
        slots={slots}
        canEdit={canEdit}
        confirming={confirming}
        onEdit={onEdit}
        onEquipToSlot={onEquipToSlot}
        onDuplicate={onDuplicate}
        onShare={onShare}
        onRequestDelete={onRequestDelete}
        onConfirmDelete={onConfirmDelete}
        onCancelDelete={onCancelDelete}
      />
    </li>
  );
}

export { PoolItemRow };
