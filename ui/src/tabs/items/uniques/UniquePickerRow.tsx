// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry DOM mouse events and readonly unique rows.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, UniqueItemOption } from "../../../backend/types";
import type { JSX, MouseEvent } from "react";
import {
  clearHoveredItemText,
  setHoveredItemText,
  useHoveredItemCleanup,
} from "../card/clipboard/item-clipboard";
import { endItemDrag, startItemDrag } from "../pool/list/item-drag";
import { isCtrlEquipClick, resolveCtrlClickSlot } from "../pool/list/equip-target";
import { ItemTypeIcon } from "../../../assets/ui-art/ItemTypeIcon";
import { catalogItemMatchesSlot } from "./unique-items";
import { itemRarity } from "../card/item-display";

interface UniquePickerRowProps {
  readonly game: Game;
  readonly row: UniqueItemOption;
  readonly selected: boolean;
  readonly canEdit: boolean;
  readonly weaponSet: number;
  readonly slots: readonly string[];
  readonly onSelect: (raw: string) => void;
  readonly onPick: () => void;
  readonly onPreview: () => void;
  readonly onPreviewEnd: () => void;
  readonly onDirectEquip?: ((slot: string, rawText: string) => Promise<boolean>) | undefined;
  readonly onAddToPool?: ((rawText: string) => Promise<boolean>) | undefined;
}

/** Lua `gsub(" %(.+%)", "")` of `Item.lua`, for bases like `Two-Toned Boots (Armour/Evasion)`. */
const BASE_SUFFIX = / \(.+\)/u;

/** Upstream `item.name` (`Item.lua`): `<title>, <base>` for rare and unique items. */
function databaseRowName(row: UniqueItemOption): string {
  const rarity = itemRarity(row.raw);
  if (rarity === "NORMAL" || rarity === "MAGIC") {
    return row.name;
  }
  return `${row.name}, ${row.base_name.replace(BASE_SUFFIX, "")}`;
}

function rowClassName(selected: boolean): string {
  if (selected) {
    return "picker-row item-row-selected";
  }
  return "picker-row";
}

/**
 * One row of upstream `ItemDBControl`: PoE 1 type icon + rarity-coloured item name.
 * Single-click selects, double-click opens, Ctrl+click adds & equips (Shift = second slot),
 * Ctrl+C copies, and drag adds/equips/shares.
 */
function UniquePickerRow({
  game,
  row,
  selected,
  canEdit,
  weaponSet,
  slots,
  onSelect,
  onPick,
  onPreview,
  onPreviewEnd,
  onDirectEquip,
  onAddToPool,
}: UniquePickerRowProps): JSX.Element {
  const rarityClass = `item-card-${itemRarity(row.raw).toLowerCase()}`;
  useHoveredItemCleanup(row.raw);

  function handleClick(event: MouseEvent): void {
    onSelect(row.raw);
    if (!canEdit || !isCtrlEquipClick(event)) {
      return;
    }
    event.preventDefault();
    const target = resolveCtrlClickSlot({
      isValidSlot: (slot) => slots.includes(slot) && catalogItemMatchesSlot(game, slot, row),
      primarySlot: row.default_slot,
      shiftKey: event.shiftKey,
      weaponSet,
    });
    if (target !== undefined && onDirectEquip !== undefined) {
      void onDirectEquip(target, row.raw);
    } else if (onAddToPool !== undefined) {
      void onAddToPool(row.raw);
    }
  }

  function handlePreview(): void {
    setHoveredItemText(row.raw);
    onPreview();
  }

  function handlePreviewEnd(): void {
    clearHoveredItemText(row.raw);
    onPreviewEnd();
  }

  return (
    // Drag on the row transfers the catalog item to the build pool, a slot, or shared items.
    // oxlint-disable-next-line jsx-a11y/no-noninteractive-element-interactions
    <li
      className={rowClassName(selected)}
      draggable={canEdit}
      onDragStart={(event) => {
        startItemDrag(event, {
          baseName: row.base_name,
          defaultSlot: row.default_slot,
          game,
          itemType: row.item_type,
          kind: "catalog",
          raw: row.raw,
        });
      }}
      onDragEnd={endItemDrag}
    >
      <button
        type="button"
        className={`item-list-entry ${rarityClass}`}
        aria-pressed={selected}
        onClick={handleClick}
        onDoubleClick={() => {
          if (canEdit) {
            onPick();
          }
        }}
        onFocus={handlePreview}
        onBlur={handlePreviewEnd}
        onMouseEnter={handlePreview}
        onMouseLeave={handlePreviewEnd}
      >
        <ItemTypeIcon game={game} itemType={row.item_type} />
        <span className="item-list-name">{databaseRowName(row)}</span>
      </button>
    </li>
  );
}

export { UniquePickerRow };
