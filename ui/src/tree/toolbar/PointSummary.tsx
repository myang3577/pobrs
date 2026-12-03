// Zero is the point count of an absent part.
/* oxlint-disable eslint/no-magic-numbers */

import type { JSX } from "react";

interface PointSummaryProps {
  /** Allocated passive points. Class start and ascendancy nodes are not in it. */
  readonly points: number;
  /** Allocated ascendancy points. */
  readonly ascendancy: number;
  /** Nodes of weapon set 1. `PoE` 2 only. */
  readonly weaponSet1: number;
  /** Nodes of weapon set 2. `PoE` 2 only. */
  readonly weaponSet2: number;
}

/**
 * Passive points that count against the normal budget. Upstream `Build.lua` takes the points used
 * less the smaller weapon set, so paired weapon set nodes do not count twice. `PoE` 1 has no
 * weapon sets.
 */
function normalPoints(points: number, weaponSet1: number, weaponSet2: number): number {
  return Math.max(0, points - Math.min(weaponSet1, weaponSet2));
}

/** The point counts of the active tree. A count of an optional part shows only when above zero. */
function PointSummary({
  points,
  ascendancy,
  weaponSet1,
  weaponSet2,
}: PointSummaryProps): JSX.Element {
  return (
    <>
      <span className="tree-points">Allocated: {normalPoints(points, weaponSet1, weaponSet2)}</span>
      {ascendancy > 0 && <span className="tree-points">Ascendancy: {ascendancy}</span>}
      {weaponSet1 > 0 && <span className="tree-points">Weapon Set 1: {weaponSet1}</span>}
      {weaponSet2 > 0 && <span className="tree-points">Weapon Set 2: {weaponSet2}</span>}
    </>
  );
}

export { PointSummary };
