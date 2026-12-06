import type { JSX } from "react";
import type { StatDelta } from "../../../backend/types";
import { StatDeltaList } from "../../../stats/StatDeltaList";

const ZERO = 0;

interface ItemDiffBadgesProps {
  readonly deltas: readonly StatDelta[];
  /** Target slot label shown in the heading when provided. */
  readonly slot?: string | undefined;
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
      <StatDeltaList
        deltas={deltas}
        variant="list"
        listClassName="item-diff-list"
        itemClassName="item-diff-badge"
      />
    </div>
  );
}

export { ItemDiffBadges };
