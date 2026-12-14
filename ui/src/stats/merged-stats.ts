// A build view is a mutable type to the rule, though the IPC data is read only.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, NonFiniteKind, StatMap } from "../backend/types";
import type { BaselineStats } from "./stat-delta";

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

/**
 * The numeric stats of a build, where a `null` stat is `NaN`: a non-finite value of unknown kind.
 */
function snapshotStats(build: Pick<BuildView, "non_finite_stats" | "stats">): BaselineStats {
  const stats: Record<string, number> = {};
  for (const [key, value] of Object.entries(mergedStats(build))) {
    stats[key] = value ?? Number.NaN;
  }
  return stats;
}

export { mergedStats, snapshotStats };
