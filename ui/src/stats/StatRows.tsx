import { capState, statText } from "./stat-row";
import type { BaselineStats } from "./stat-delta";
import { DeltaBadge } from "./DeltaBadge";
import type { JSX } from "react";
import type { StatMap } from "../backend/types";
import type { StatRow } from "./stat-row";
import { statDelta } from "./stat-delta";

interface StatRowsProps {
  readonly rows: readonly StatRow[];
  readonly stats: StatMap;
  /** Stats of the pinned baseline. A row that differs from it shows the change. */
  readonly baseline?: BaselineStats | undefined;
}

/** Label and value of each stat. A resistance shows its overcap, and a pool its unreserved part. */
function StatRows({ rows, stats, baseline }: StatRowsProps): JSX.Element {
  return (
    <dl>
      {rows.map((stat) => {
        const delta = statDelta(stats, baseline, stat.key);
        return (
          <div key={stat.key} className="stat-row" data-stat={stat.key}>
            <dt>{stat.label}</dt>
            <dd data-cap={capState(stats, stat)} title={stat.joinLegend}>
              {statText(stats, stat)}
              {delta !== undefined && <DeltaBadge delta={delta} />}
            </dd>
          </div>
        );
      })}
    </dl>
  );
}

export { StatRows };
