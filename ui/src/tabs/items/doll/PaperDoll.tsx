// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CSSProperties, JSX } from "react";
import {
  DOLL_CELLS,
  cellSlot,
  consumableGroupLabel,
  consumableSlotsForGame,
  isPlacedSlot,
  standbyWeaponSlots,
} from "./doll-layout";
import type { Game, ItemView } from "../../../backend/types";
import {
  clearHoveredItemText,
  setHoveredItemText,
  useHoveredItemCleanup,
} from "../card/clipboard/item-clipboard";
import { gearSocketsByParent, parseGearSocketSlot } from "./slots/gear-sockets";
import { ConsumableToggle } from "./ConsumableToggle";
import { DollSlot } from "./DollSlot";
import { DollTooltip } from "./DollTooltip";
import { GearSocketChips } from "./GearSocketChips";
import { isToggleableConsumableSlot } from "../../../header/game-metadata";
import { useState } from "react";

interface PaperDollProps {
  readonly game: Game;
  /** Slots that the build can use. */
  readonly slots: readonly string[];
  readonly items: readonly ItemView[];
  readonly selectedSlot: string;
  /** Active weapon set (`1..=3`). Its weapons show in the main weapon cells. */
  readonly weaponSet: number;
  /** Available weapon sets (`2` or `3`). */
  readonly weaponSetCount?: number | undefined;
  readonly onSelect: (slot: string) => void;
  /** Toggles an equipped flask or charm. */
  readonly onToggleFlask: (slot: string) => Promise<boolean>;
  /** Equips a pool item that the user drops on a slot that it fits. */
  readonly onDropItem?: ((itemId: number, slot: string) => Promise<boolean>) | undefined;
}

/** Slots below the grid. Limbs of PoE 2, and Grafts or the Wickerman of PoE 1. */
const OTHER_SLOTS_LABEL: Readonly<Record<Game, string>> = {
  poe1: "Other slots",
  poe2: "Limbs",
};
const NO_STYLE: CSSProperties = {};
const NO_SOCKETS: readonly string[] = [];

/** A slot with jewel sockets or an active checkbox leaves its grid position to its cell. */
function ownStyle(style: CSSProperties, wrapped: boolean): CSSProperties {
  if (wrapped) {
    return NO_STYLE;
  }
  return style;
}

/** Hovered item state of the doll tooltip. The hovered item is also the Ctrl/Cmd+C target. */
function useDollPreview(): {
  readonly preview: ItemView | undefined;
  readonly handlePreview: (item: ItemView) => void;
  readonly handlePreviewEnd: () => void;
} {
  const [preview, setPreview] = useState<ItemView>();
  useHoveredItemCleanup(preview?.raw);
  return {
    handlePreview: (item) => {
      setHoveredItemText(item.raw);
      setPreview(item);
    },
    handlePreviewEnd: () => {
      if (preview !== undefined) {
        clearHoveredItemText(preview.raw);
      }
      setPreview(undefined);
    },
    preview,
  };
}

/**
 * Game-aware equipment grid like the PoB item tab: weapons, armour, and jewellery in place,
 * jewel socket sub-slots, standby weapon swap slots, and game-specific flasks/charms with active
 * checkboxes. Hover or focus shows the item card.
 */
function PaperDoll({
  game,
  slots,
  items,
  selectedSlot,
  weaponSet,
  weaponSetCount = 2,
  onSelect,
  onToggleFlask,
  onDropItem,
}: PaperDollProps): JSX.Element {
  const { preview, handlePreview, handlePreviewEnd } = useDollPreview();
  const bySlot = new Map(items.map((item) => [item.slot, item]));
  const cells = DOLL_CELLS.filter(({ slot }) => slots.includes(slot));
  const swapSlots = standbyWeaponSlots(weaponSet, weaponSetCount);
  const consumableSlots = consumableSlotsForGame(game);
  const gearSockets = gearSocketsByParent(slots);
  const others = slots.filter(
    (slot) => !isPlacedSlot(game, slot) && parseGearSocketSlot(slot) === undefined,
  );
  function renderSlot(slot: string, style: CSSProperties): JSX.Element {
    const item = bySlot.get(slot);
    const sockets = gearSockets.get(slot) ?? NO_SOCKETS;
    const toggleable = item !== undefined && isToggleableConsumableSlot(game, slot);
    const wrapped = toggleable || sockets.length > 0;
    const dollSlot = (
      <DollSlot
        key={slot}
        slot={slot}
        item={item}
        selected={slot === selectedSlot}
        inactive={toggleable && !item.active}
        style={ownStyle(style, wrapped)}
        onSelect={onSelect}
        onPreview={handlePreview}
        onPreviewEnd={handlePreviewEnd}
        onDropItem={onDropItem}
      />
    );
    if (!wrapped) {
      return dollSlot;
    }
    return (
      <div key={slot} className="doll-cell" style={style}>
        {dollSlot}
        {toggleable && (
          <ConsumableToggle slot={slot} active={item.active} onToggle={onToggleFlask} />
        )}
        {sockets.length > 0 && (
          <GearSocketChips
            game={game}
            parent={slot}
            sockets={sockets}
            bySlot={bySlot}
            selectedSlot={selectedSlot}
            onSelect={onSelect}
            onPreview={handlePreview}
            onPreviewEnd={handlePreviewEnd}
          />
        )}
      </div>
    );
  }
  return (
    <div className="paper-doll" role="group" aria-label="Equipment">
      <div className="doll-grid">
        {cells.map(({ slot, column, row }) =>
          renderSlot(cellSlot(slot, weaponSet), { gridColumn: column, gridRow: row }),
        )}
      </div>
      <div className="doll-strip" role="group" aria-label="Weapon swap">
        {swapSlots.map((slot) => renderSlot(slot, NO_STYLE))}
      </div>
      <div className="doll-strip" role="group" aria-label={consumableGroupLabel(game)}>
        {consumableSlots.map((slot) => renderSlot(slot, NO_STYLE))}
      </div>
      {others.length > 0 && (
        <div className="doll-strip" role="group" aria-label={OTHER_SLOTS_LABEL[game]}>
          {others.map((slot) => renderSlot(slot, NO_STYLE))}
        </div>
      )}
      {preview !== undefined && <DollTooltip item={preview} />}
    </div>
  );
}

export { PaperDoll };
export type { PaperDollProps };
