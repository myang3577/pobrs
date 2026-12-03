// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { JSX } from "react";
import type { StatMap } from "./backend/types";
import type { StatRow } from "./stat-groups";
import { formatStat } from "./stat-groups";

interface StatRowsProps {
  readonly rows: readonly StatRow[];
  readonly stats: StatMap;
}

function overcapText(stats: StatMap, stat: StatRow): string {
  if (stat.overcapKey === undefined) {
    return "";
  }
  const overcap = stats[stat.overcapKey];
  if (typeof overcap !== "number" || overcap <= 0) {
    return "";
  }
  return `(+${formatStat(overcap, "percent")})`;
}

/** Label and value of each stat. A resistance shows its overcap. */
function StatRows({ rows, stats }: StatRowsProps): JSX.Element {
  return (
    <dl>
      {rows.map((stat) => (
        <div key={stat.key} className="stat-row" data-stat={stat.key}>
          <dt>{stat.label}</dt>
          <dd>
            {formatStat(stats[stat.key], stat.format)}
            {overcapText(stats, stat)}
          </dd>
        </div>
      ))}
    </dl>
  );
}

export { StatRows };
