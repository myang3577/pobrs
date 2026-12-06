// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { JSX } from "react";
import type { StatDelta } from "../../../backend/types";

const PERCENT_SCALE = 100;
const ZERO = 0;

interface ItemDiffBadgesProps {
  readonly deltas: readonly StatDelta[];
  /** Target slot label shown in the heading when provided. */
  readonly slot?: string | undefined;
}

const DELTA_FORMAT = new Intl.NumberFormat("en-US", {
  maximumFractionDigits: 1,
  signDisplay: "exceptZero",
});

function formatStatChange(entry: StatDelta): string {
  if (entry.stat === "MovementSpeedMod") {
    return `${DELTA_FORMAT.format(entry.delta * PERCENT_SCALE)}%`;
  }
  return DELTA_FORMAT.format(entry.delta);
}

function badgeClass(delta: number): string {
  if (delta > ZERO) {
    return "item-diff-badge diff-pos";
  }
  return "item-diff-badge diff-neg";
}

function headingForSlot(slot: string | undefined): string {
  if (slot === undefined || slot === "") {
    return "Stat changes";
  }
  return `Equip in ${slot}`;
}

/** Compact stat-diff preview badges shown for item hover/select and edit previews. */
function ItemDiffBadges({ deltas, slot }: ItemDiffBadgesProps): JSX.Element | undefined {
  if (deltas.length === ZERO) {
    return undefined;
  }
  return (
    <div className="item-diff-badges" aria-label="Item stat diff preview">
      <div className="muted item-diff-heading">{headingForSlot(slot)}:</div>
      <ul className="item-diff-list">
        {deltas.map((entry) => (
          <li key={entry.stat} className={badgeClass(entry.delta)}>
            {formatStatChange(entry)} {entry.stat}
          </li>
        ))}
      </ul>
    </div>
  );
}

export { ItemDiffBadges };
