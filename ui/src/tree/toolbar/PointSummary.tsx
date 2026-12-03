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

/** The point counts of the active tree. A count of an optional part shows only when above zero. */
function PointSummary({
  points,
  ascendancy,
  weaponSet1,
  weaponSet2,
}: PointSummaryProps): JSX.Element {
  return (
    <>
      <span className="tree-points">Allocated: {points}</span>
      {ascendancy > 0 && <span className="tree-points">Ascendancy: {ascendancy}</span>}
      {weaponSet1 > 0 && <span className="tree-points">Weapon Set 1: {weaponSet1}</span>}
      {weaponSet2 > 0 && <span className="tree-points">Weapon Set 2: {weaponSet2}</span>}
    </>
  );
}

export { PointSummary };
