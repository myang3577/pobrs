import { capState, statText } from "./stat-row";
import type { JSX } from "react";
import type { StatMap } from "../backend/types";
import type { StatRow } from "./stat-row";

interface StatRowsProps {
  readonly rows: readonly StatRow[];
  readonly stats: StatMap;
}

/** Label and value of each stat. A resistance shows its overcap, and a pool its unreserved part. */
function StatRows({ rows, stats }: StatRowsProps): JSX.Element {
  return (
    <dl>
      {rows.map((stat) => (
        <div key={stat.key} className="stat-row" data-stat={stat.key}>
          <dt>{stat.label}</dt>
          <dd data-cap={capState(stats, stat)} title={stat.joinLegend}>
            {statText(stats, stat)}
          </dd>
        </div>
      ))}
    </dl>
  );
}

export { StatRows };
