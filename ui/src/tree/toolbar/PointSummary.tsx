// Zero is the point count of an absent part and the budget of a build without one.
/* oxlint-disable eslint/no-magic-numbers */

// One count is a small local component of the summary.
/* oxlint-disable react/no-multi-comp */

import type { AllocationCounts, WeaponSetCounts } from "../../backend/types";
import type { JSX } from "react";

interface PointSummaryProps {
  readonly counts: AllocationCounts;
  /** Nodes of weapon set 1. `PoE` 2 only. Used when `counts` has no weapon set counts. */
  readonly weaponSet1: number;
  /** Nodes of weapon set 2. `PoE` 2 only. Used when `counts` has no weapon set counts. */
  readonly weaponSet2: number;
}

/**
 * Passive points that count against the normal budget. Upstream `Build.lua` takes the points used
 * less the smaller weapon set, so paired weapon set nodes do not count twice. The backend sends
 * this value with the weapon set counts.
 */
function budgetPoints(counts: AllocationCounts, sets: WeaponSetCounts): number {
  if (counts.weapon_sets !== undefined) {
    return counts.budget_points;
  }
  return Math.max(0, counts.budget_points - Math.min(sets.set1, sets.set2));
}

interface BudgetProps {
  readonly label: string;
  readonly used: number;
  /** The budget. Zero shows only `used`. */
  readonly max: number;
}

function budgetText(used: number, max: number): string {
  if (max > 0) {
    return `${used} / ${max}`;
  }
  return `${used}`;
}

/** One point count. Over the budget, it shows in red like upstream. */
function Budget({ label, used, max }: BudgetProps): JSX.Element {
  if (max > 0 && used > max) {
    return (
      <span className="tree-points point-summary-over" title="Over the point budget">
        {label}: {budgetText(used, max)}
      </span>
    );
  }
  return (
    <span className="tree-points">
      {label}: {budgetText(used, max)}
    </span>
  );
}

/**
 * The point counts and budgets of the active tree, like upstream `Build.lua`. The ascendancy and
 * weapon set counts show only above zero, so a new build shows one count.
 */
function PointSummary({ counts, weaponSet1, weaponSet2 }: PointSummaryProps): JSX.Element {
  const sets = counts.weapon_sets ?? { max: 0, set1: weaponSet1, set2: weaponSet2 };
  return (
    <>
      <Budget label="Allocated" used={budgetPoints(counts, sets)} max={counts.max_points} />
      {counts.ascendancy > 0 && (
        <Budget label="Ascendancy" used={counts.ascendancy} max={counts.max_ascendancy} />
      )}
      {sets.set1 > 0 && <Budget label="Weapon Set 1" used={sets.set1} max={sets.max} />}
      {sets.set2 > 0 && <Budget label="Weapon Set 2" used={sets.set2} max={sets.max} />}
    </>
  );
}

export { PointSummary };
