// Props carry readonly mod arrays.

import type { ItemRollableMod } from "../../../backend/types";
import type { JSX } from "react";
import { ModRangeRow } from "./ModRangeRow";

const EMPTY_COUNT = 0;

interface ModRangeControlsProps {
  readonly itemId: number;
  readonly mods: readonly ItemRollableMod[];
  readonly disabled: boolean;
  readonly onSetModRange: (itemId: number, lineId: number, value: number) => Promise<boolean>;
}

/** Roll sliders (0–100%) for active ranged modifiers in parser saved ID order. */
function ModRangeControls({
  itemId,
  mods,
  disabled,
  onSetModRange,
}: ModRangeControlsProps): JSX.Element | undefined {
  if (mods.length === EMPTY_COUNT) {
    return undefined;
  }
  return (
    <div className="item-control-section" aria-label="Modifier rolls">
      <div className="item-control-title">Modifier Rolls</div>
      <div className="mod-range-list">
        {mods.map((mod) => (
          <ModRangeRow
            key={mod.line_id}
            itemId={itemId}
            mod={mod}
            disabled={disabled}
            onCommit={onSetModRange}
          />
        ))}
      </div>
    </div>
  );
}

export { ModRangeControls };
