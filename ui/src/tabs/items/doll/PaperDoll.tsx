// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CSSProperties, JSX } from "react";
import type { Game, ItemView } from "../../../backend/types";
import {
  cellSlot,
  consumableGroupLabel,
  consumableSlotsForGame,
  dollCellsForGame,
  isPlacedSlot,
  standbyWeaponSlots,
} from "./doll-layout";
import { DollSlot } from "./DollSlot";
import { ItemCard } from "../card/ItemCard";
import { useState } from "react";

interface PaperDollProps {
  readonly game: Game;
  readonly items: readonly ItemView[];
  readonly selected: ItemView | undefined;
  /** Whether weapon set II is active. The swap weapons show in the weapon cells then. */
  readonly useSecondWeaponSet: boolean;
  readonly onSelect: (slot: string) => void;
}

const NO_STYLE: CSSProperties = {};

/**
 * Game-aware equipment grid like the PoB item tab: weapons, armour, and jewellery in place,
 * standby weapon swap slots, and game-specific flasks/charms. Hover or focus shows the item card.
 */
function PaperDoll({
  game,
  items,
  selected,
  useSecondWeaponSet,
  onSelect,
}: PaperDollProps): JSX.Element {
  const [preview, setPreview] = useState<ItemView>();
  const bySlot = new Map(items.map((item) => [item.slot, item]));
  const cells = dollCellsForGame(game);
  const swapSlots = standbyWeaponSlots(useSecondWeaponSet);
  const consumableSlots = consumableSlotsForGame(game);
  const others = items.filter((item) => !isPlacedSlot(game, item.slot));
  function renderSlot(slot: string, style: CSSProperties): JSX.Element {
    const item = bySlot.get(slot);
    return (
      <DollSlot
        key={slot}
        slot={slot}
        item={item}
        selected={item !== undefined && item === selected}
        style={style}
        onSelect={onSelect}
        onPreview={setPreview}
        onPreviewEnd={() => {
          setPreview(undefined);
        }}
      />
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
          <ItemCard raw={preview.raw} label="Item tooltip" />
        </div>
      )}
    </div>
  );
}

export { PaperDoll };
