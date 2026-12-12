import type { ItemSlotDiff } from "../card/slot-diff";
import type { JSX } from "react";
import { StatDeltaList } from "../../../stats/StatDeltaList";
import { useShowDiffs } from "../../../shared/diff-visibility/diff-visibility";

const ZERO = 0;

interface ItemDiffBadgesProps {
  /** Diff sections in display order. Sections without deltas are hidden. */
  readonly diffs: readonly ItemSlotDiff[];
}

/**
 * Compact stat-diff preview badges shown for item hover/select and edit previews. Hidden while
 * Ctrl+D hides diffs.
 */
function ItemDiffBadges({ diffs }: ItemDiffBadgesProps): JSX.Element | undefined {
  const showDiffs = useShowDiffs();
  const shown = diffs.filter((diff) => diff.deltas.length > ZERO);
  if (!showDiffs || shown.length === ZERO) {
    return undefined;
  }
  return (
    <div className="item-diff-badges" aria-label="Item stat diff preview">
      {shown.map((diff) => (
        <section key={diff.heading} className="item-diff-section" aria-label={diff.heading}>
          <div className="muted item-diff-heading">{diff.heading}:</div>
          <StatDeltaList
            deltas={diff.deltas}
            variant="list"
            listClassName="item-diff-list"
            itemClassName="item-diff-badge"
          />
        </section>
      ))}
    </div>
  );
}

export { ItemDiffBadges };
