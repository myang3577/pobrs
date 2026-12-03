// A build view is a mutable type to the rule, though the IPC data is read only.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, NonFiniteKind, StatMap } from "../backend/types";

const NON_FINITE_VALUES: Readonly<Record<NonFiniteKind, number>> = {
  "-inf": Number.NEGATIVE_INFINITY,
  inf: Number.POSITIVE_INFINITY,
  nan: Number.NaN,
};

/**
 * Every numeric stat of a build. The IPC lists non-finite stats by name and kind, as JSON has no
 * form for them. This puts them back as `Infinity`, `-Infinity`, and `NaN`, so a stat that went
 * non-finite stays in the sidebar, the cards, and the table.
 */
function mergedStats(build: Pick<BuildView, "non_finite_stats" | "stats">): StatMap {
  return {
    ...build.stats,
    ...Object.fromEntries(
      Object.entries(build.non_finite_stats).map(([name, kind]) => [name, NON_FINITE_VALUES[kind]]),
    ),
  };
}

export { mergedStats };
