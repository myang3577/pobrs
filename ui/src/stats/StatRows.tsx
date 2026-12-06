// Inline handlers are idiomatic React; memoizing each button adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { capState, statText } from "./stat-row";
import type { BaselineStats } from "./stat-delta";
import { DeltaBadge } from "./DeltaBadge";
import type { JSX } from "react";
import type { StatMap } from "../backend/types";
import type { StatRow } from "./stat-row";
import { statDelta } from "./stat-delta";

/** Interactive breakdown selection state shared by stat lists and tables. */
interface StatSelection {
  readonly selectableStats: ReadonlySet<string>;
  readonly selectedStat: string | undefined;
  readonly onSelectStat: (statKey: string) => void;
}

interface StatRowsProps {
  readonly rows: readonly StatRow[];
  readonly stats: StatMap;
  /** Stats of the pinned baseline. A row that differs from it shows the change. */
  readonly baseline?: BaselineStats | undefined;
  readonly selection?: StatSelection | undefined;
}

function dataFlag(active: boolean): "true" | undefined {
  if (active) {
    return "true";
  }
  return undefined;
}

function renderRowLabel(
  stat: StatRow,
  selection: StatSelection | undefined,
  selected: boolean,
): JSX.Element | string {
  if (selection === undefined || !selection.selectableStats.has(stat.key)) {
    return stat.label;
  }
  return (
    <button
      type="button"
      className="stat-select-btn"
      aria-pressed={selected}
      onClick={() => {
        selection.onSelectStat(stat.key);
      }}
    >
      {stat.label}
    </button>
  );
}

/** Label and value of each stat. A resistance shows its overcap, and a pool its unreserved part. */
function StatRows({ rows, stats, baseline, selection }: StatRowsProps): JSX.Element {
  return (
    <dl>
      {rows.map((stat) => {
        const delta = statDelta(stats, baseline, stat.key);
        const selectable = selection !== undefined && selection.selectableStats.has(stat.key);
        const selected = selectable && selection.selectedStat === stat.key;
        return (
          <div
            key={stat.key}
            className="stat-row"
            data-stat={stat.key}
            data-selectable={dataFlag(selectable)}
            data-selected={dataFlag(selected)}
          >
            <dt>{renderRowLabel(stat, selection, selected)}</dt>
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
export type { StatSelection };
