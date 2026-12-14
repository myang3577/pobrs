// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game } from "../../../../backend/types";
import type { JSX, MouseEvent } from "react";
import { allowItemDrop, endItemDrag, startItemDrag, takeDraggedItem } from "./item-drag";
import {
  clearHoveredItemText,
  setHoveredItemText,
  useHoveredItemCleanup,
} from "../../card/clipboard/item-clipboard";
import { isCtrlEquipClick, resolveCtrlClickSlot } from "./equip-target";
import { isDeleteKey, selectableRowClassName } from "./row-helpers";
import type { DraggedItem } from "./item-drag";
import { ItemTypeIcon } from "../../../../assets/ui-art/ItemTypeIcon";
import type { SetNames } from "./set-names";
import { itemRarity } from "../../card/item-display";
import { usageSuffixOf } from "../pool-slot";

interface PoolItemRowProps {
  readonly game: Game;
  readonly item: BuildItemView;
  readonly selected: boolean;
  readonly weaponSet: number;
  readonly canEdit: boolean;
  readonly socketedIds: ReadonlySet<number>;
  readonly sets: SetNames;
  readonly onSelect: (itemId: number) => void;
  readonly onHover?: ((item: BuildItemView) => void) | undefined;
  readonly onHoverEnd?: (() => void) | undefined;
  readonly onEdit: (itemId: number) => void;
  readonly onEquipToSlot?: ((itemId: number, slot: string) => void) | undefined;
  readonly onUnequipSlot?: ((slot: string) => void) | undefined;
  readonly onRequestDelete: (item: BuildItemView) => void;
  /** Moves a dropped pool item before this one. `undefined` while the list order cannot change. */
  readonly onMoveBefore?: ((itemId: number, beforeId: number) => void) | undefined;
  readonly onDropCatalog?: ((rawText: string) => void) | undefined;
  readonly onDropShared?: ((sharedId: number) => void) | undefined;
}

function acceptsRowDrop(dropped: DraggedItem, props: PoolItemRowProps): boolean {
  if (dropped.kind === "pool") {
    return props.onMoveBefore !== undefined && dropped.id !== props.item.id;
  }
  if (dropped.kind === "catalog") {
    return props.canEdit && props.onDropCatalog !== undefined;
  }
  return props.canEdit && props.onDropShared !== undefined;
}

function dispatchRowDrop(dropped: DraggedItem, props: PoolItemRowProps): void {
  if (dropped.kind === "pool") {
    props.onMoveBefore?.(dropped.id, props.item.id);
    return;
  }
  if (dropped.kind === "catalog") {
    props.onDropCatalog?.(dropped.raw);
    return;
  }
  props.onDropShared?.(dropped.id);
}

function toggleCtrlEquip(props: PoolItemRowProps, target: string): void {
  if (props.item.equipped_slot === target) {
    props.onUnequipSlot?.(target);
    return;
  }
  props.onEquipToSlot?.(props.item.id, target);
}

function handleRowClick(event: MouseEvent, props: PoolItemRowProps): void {
  const { canEdit, item, onSelect, weaponSet } = props;
  onSelect(item.id);
  if (!canEdit || item.is_jewel || !isCtrlEquipClick(event)) {
    return;
  }
  const [primarySlot] = item.compatible_slots;
  const target = resolveCtrlClickSlot({
    isValidSlot: (slot) => item.compatible_slots.includes(slot),
    primarySlot,
    shiftKey: event.shiftKey,
    weaponSet,
  });
  if (target === undefined) {
    return;
  }
  event.preventDefault();
  toggleCtrlEquip(props, target);
}

/**
 * One item row in upstream `ItemListControl`: PoE 1 type icon, rarity-coloured name, and
 * `(Unused)` / `(Used in 'X')` suffix. Single-click selects, double-click opens, Ctrl+click
 * toggles equip (Shift = second slot), Ctrl+C copies, Delete removes, and drag reorders or shares.
 */
function PoolItemRow(props: PoolItemRowProps): JSX.Element {
  const { canEdit, game, item, onEdit, onHover, onHoverEnd, onRequestDelete, selected } = props;
  const rarityClass = `item-card-${itemRarity(item.raw).toLowerCase()}`;
  const suffix = usageSuffixOf(item, props.sets, props.socketedIds);
  useHoveredItemCleanup(item.raw);

  function accepts(dropped: DraggedItem): boolean {
    return acceptsRowDrop(dropped, props);
  }

  function handlePreview(): void {
    setHoveredItemText(item.raw);
    onHover?.(item);
  }

  function handlePreviewEnd(): void {
    clearHoveredItemText(item.raw);
    onHoverEnd?.();
  }

  return (
    // Drag on the row moves, equips, or shares the item; keyboard gestures live on the button.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <li
      className={selectableRowClassName(selected)}
      draggable={canEdit}
      onDragStart={(event) => {
        startItemDrag(event, {
          id: item.id,
          kind: "pool",
          raw: item.raw,
          slots: item.compatible_slots,
        });
      }}
      onDragEnd={endItemDrag}
      onDragOver={(event) => {
        allowItemDrop(event, accepts);
      }}
      onDrop={(event) => {
        const dropped = takeDraggedItem(event, accepts);
        if (dropped !== undefined) {
          event.stopPropagation();
          dispatchRowDrop(dropped, props);
        }
      }}
    >
      <button
        type="button"
        className={`item-list-entry ${rarityClass}`}
        aria-pressed={selected}
        onClick={(event) => {
          handleRowClick(event, props);
        }}
        onDoubleClick={() => {
          if (canEdit) {
            onEdit(item.id);
          }
        }}
        onKeyDown={(event) => {
          if (canEdit && isDeleteKey(event)) {
            event.preventDefault();
            onRequestDelete(item);
          }
        }}
        onFocus={handlePreview}
        onBlur={handlePreviewEnd}
        onMouseEnter={handlePreview}
        onMouseLeave={handlePreviewEnd}
      >
        <ItemTypeIcon game={game} buildItem={item} />
        <span className="item-list-name">{item.title}</span>
        {suffix !== undefined && <span className="item-list-suffix"> {suffix}</span>}
      </button>
    </li>
  );
}

export { PoolItemRow };
