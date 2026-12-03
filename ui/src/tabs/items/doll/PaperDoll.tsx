// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { CONSUMABLE_SLOT, DOLL_CELLS, SWAP_SLOTS, isPlacedSlot } from "./doll-layout";
import type { CSSProperties, JSX } from "react";
import { DollSlot } from "./DollSlot";
import { ItemCard } from "../card/ItemCard";
import type { ItemView } from "../../../backend/types";
import { useState } from "react";

interface PaperDollProps {
  readonly items: readonly ItemView[];
  readonly selected: ItemView | undefined;
  /** Whether weapon set II is active. The swap weapons show then. */
  readonly useSecondWeaponSet: boolean;
  readonly onSelect: (slot: string) => void;
}

const NO_STYLE: CSSProperties = {};

/**
 * Equipment grid like the PoB item tab: weapons, armour, and jewellery in place, then flasks and
 * charms, and the swap weapons when weapon set II is active. Hover or focus shows the item card.
 */
function PaperDoll({ items, selected, useSecondWeaponSet, onSelect }: PaperDollProps): JSX.Element {
  const [preview, setPreview] = useState<ItemView>();
  const bySlot = new Map(items.map((item) => [item.slot, item]));
  const consumables = items.filter((item) => CONSUMABLE_SLOT.test(item.slot));
  const others = items.filter((item) => !isPlacedSlot(item.slot));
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
        {DOLL_CELLS.map(({ slot, column, row }) =>
          renderSlot(slot, { gridColumn: column, gridRow: row }),
        )}
      </div>
      {consumables.length > 0 && (
        <div className="doll-strip" role="group" aria-label="Flasks and charms">
          {consumables.map(({ slot }) => renderSlot(slot, NO_STYLE))}
        </div>
      )}
      {useSecondWeaponSet && (
        <div className="doll-strip" role="group" aria-label="Swap weapons">
          {SWAP_SLOTS.map((slot) => renderSlot(slot, NO_STYLE))}
        </div>
      )}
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
