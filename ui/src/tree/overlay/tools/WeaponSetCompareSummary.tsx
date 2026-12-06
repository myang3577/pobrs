import type { JSX } from "react";
import type { TreeSpecDiff } from "../../../backend/types";

const EMPTY_COUNT = 0;
const FIRST_INDEX = 0;

/** PoE 2 weapon-set node changes, which the tree overlay does not draw. */
function WeaponSetCompareSummary({
  diff,
}: {
  readonly diff: TreeSpecDiff;
}): JSX.Element | undefined {
  const changed = diff.weapon_set_diffs.filter(
    (set) => set.added_nodes.length > EMPTY_COUNT || set.removed_nodes.length > EMPTY_COUNT,
  );
  if (changed.length === EMPTY_COUNT) {
    return undefined;
  }
  return (
    <span className="tree-compare-legend" aria-label="Weapon set compare summary">
      {changed.map((set, index) => (
        <span key={set.set_number}>
          {index > FIRST_INDEX && "; "}
          {`Weapon set ${set.set_number}: `}
          <span className="compare-added">+{set.added_nodes.length}</span>
          {" / "}
          <span className="compare-removed">-{set.removed_nodes.length}</span>
        </span>
      ))}
    </span>
  );
}

export { WeaponSetCompareSummary };
