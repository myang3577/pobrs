// Zero is the point count of an absent part and the budget of a build without one.
/* oxlint-disable eslint/no-magic-numbers */

// One count is a small local component of the summary.
/* oxlint-disable react/no-multi-comp */

import type { AllocationCounts, WeaponSetCounts } from "../../../backend/types";
import type { JSX } from "react";
import { progressText } from "./point-progress";

interface BudgetProps {
  readonly label: string;
  /** The full name of the points, for the tooltip. */
  readonly title: string;
  readonly used: number;
  /** The budget. Zero shows only `used`. */
  readonly max: number;
  /** More lines of the tooltip. */
  readonly detail?: string | undefined;
}

function tooltipOf(title: string, detail: string | undefined): string {
  if (detail === undefined) {
    return title;
  }
  return `${title}\n${detail}`;
}

function budgetText(used: number, max: number): string {
  if (max > 0) {
    return `${used} / ${max}`;
  }
  return `${used}`;
}

/** One point count. Over the budget, it shows in red like upstream. */
function Budget({ label, title, used, max, detail }: BudgetProps): JSX.Element {
  if (max > 0 && used > max) {
    return (
      <span
        className="tree-points point-summary-over"
        title={tooltipOf(`${title}: over the budget`, detail)}
      >
        {label}: {budgetText(used, max)}
      </span>
    );
  }
  return (
    <span className="tree-points" title={tooltipOf(title, detail)}>
      {label}: {budgetText(used, max)}
    </span>
  );
}

/**
 * The passive and ascendancy points and budgets of the active tree, like upstream `Build.lua`.
 * Their tooltip shows the level and act that the points need.
 * The ascendancy count shows only above zero, so a new build shows one count.
 */
function PointSummary({ counts }: { readonly counts: AllocationCounts }): JSX.Element {
  return (
    <>
      <Budget
        label="Allocated"
        title="Passive points"
        used={counts.budget_points}
        max={counts.max_points}
        detail={progressText(counts.progress)}
      />
      {counts.ascendancy > 0 && (
        <Budget
          label="Asc"
          title="Ascendancy points"
          used={counts.ascendancy}
          max={counts.max_ascendancy}
          detail={progressText(counts.progress)}
        />
      )}
    </>
  );
}

/** The weapon set points of a `PoE` 2 tree. Each count shows only above zero. */
function WeaponSetPoints({ sets }: { readonly sets: WeaponSetCounts }): JSX.Element {
  const { max, set1, set2 } = sets;
  return (
    <>
      {set1 > 0 && (
        <Budget label="Weapon Set 1" title="Weapon set 1 points" used={set1} max={max} />
      )}
      {set2 > 0 && (
        <Budget label="Weapon Set 2" title="Weapon set 2 points" used={set2} max={max} />
      )}
    </>
  );
}

export { PointSummary, WeaponSetPoints };
