// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CSSProperties, JSX } from "react";
import type { Game, ItemView } from "../../../backend/types";
import { abyssalSocketsByParent, isAbyssalSocketSlot } from "./abyssal-sockets";
import {
  cellSlot,
  consumableGroupLabel,
  consumableSlotsForGame,
  dollCellsForGame,
  isPlacedSlot,
  standbyWeaponSlots,
} from "./doll-layout";
import {
  clearHoveredItemText,
  setHoveredItemText,
  useHoveredItemCleanup,
} from "../card/clipboard/item-clipboard";
import { AbyssalSocketChips } from "./AbyssalSocketChips";
import { ConsumableToggle } from "./ConsumableToggle";
import { DollSlot } from "./DollSlot";
import { ItemCard } from "../card/ItemCard";
import { isToggleableConsumableSlot } from "../../../header/game-metadata";
import { useState } from "react";

interface PaperDollProps {
  readonly game: Game;
  readonly items: readonly ItemView[];
  readonly selected: ItemView | undefined;
  /** Whether weapon set II is active. The swap weapons show in the weapon cells then. */
  readonly useSecondWeaponSet: boolean;
  readonly onSelect: (slot: string) => void;
  /** Toggles an equipped flask or charm. */
  readonly onToggleFlask: (slot: string) => Promise<boolean>;
}

const NO_STYLE: CSSProperties = {};
const NO_SOCKETS: readonly string[] = [];

/** A slot with abyssal sockets or an active checkbox leaves its grid position to its cell. */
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
 * abyssal socket sub-slots, standby weapon swap slots, and game-specific flasks/charms with active
 * checkboxes. Hover or focus shows the item card.
 */
function PaperDoll({
  game,
  items,
  selected,
  useSecondWeaponSet,
  onSelect,
  onToggleFlask,
}: PaperDollProps): JSX.Element {
  const { preview, handlePreview, handlePreviewEnd } = useDollPreview();
  const bySlot = new Map(items.map((item) => [item.slot, item]));
  const cells = dollCellsForGame(game);
  const swapSlots = standbyWeaponSlots(useSecondWeaponSet);
  const consumableSlots = consumableSlotsForGame(game);
  const abyssalSockets = abyssalSocketsByParent(game, items);
  const others = items.filter(
    (item) => !isPlacedSlot(game, item.slot) && !isAbyssalSocketSlot(item.slot),
  );
  function renderSlot(slot: string, style: CSSProperties): JSX.Element {
    const item = bySlot.get(slot);
    const sockets = abyssalSockets.get(slot) ?? NO_SOCKETS;
    const toggleable = item !== undefined && isToggleableConsumableSlot(game, slot);
    const wrapped = toggleable || sockets.length > 0;
    const dollSlot = (
      <DollSlot
        key={slot}
        slot={slot}
        item={item}
        selected={item !== undefined && item === selected}
        inactive={toggleable && !item.active}
        style={ownStyle(style, wrapped)}
        onSelect={onSelect}
        onPreview={handlePreview}
        onPreviewEnd={handlePreviewEnd}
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
          <AbyssalSocketChips
            parent={slot}
            sockets={sockets}
            bySlot={bySlot}
            selected={selected}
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
          renderSlot(cellSlot(slot, useSecondWeaponSet), { gridColumn: column, gridRow: row }),
        )}
      </div>
      <div className="doll-strip" role="group" aria-label="Weapon swap">
        {swapSlots.map((slot) => renderSlot(slot, NO_STYLE))}
      </div>
      <div className="doll-strip" role="group" aria-label={consumableGroupLabel(game)}>
        {consumableSlots.map((slot) => renderSlot(slot, NO_STYLE))}
      </div>
      {others.length > 0 && (
        <div className="doll-strip" role="group" aria-label="Other slots">
          {others.map(({ slot }) => renderSlot(slot, NO_STYLE))}
        </div>
      )}
      {preview !== undefined && (
        <div className="doll-tooltip" role="tooltip">
          <ItemCard raw={preview.raw} base={preview.craft_state} label="Item tooltip" />
        </div>
      )}
    </div>
  );
}

export { PaperDoll };
export type { PaperDollProps };
