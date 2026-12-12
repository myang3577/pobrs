// Inline handlers are idiomatic React; memoizing each button adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BaselineStats } from "./stat-delta";
import { DeltaBadge } from "./DeltaBadge";
import type { JSX } from "react";
import type { SidebarRow } from "../backend/types/calcs";
import type { StatMap } from "../backend/types";
import { statDelta } from "./stat-delta";

/** Interactive breakdown selection state shared by stat lists and tables. */
interface StatSelection {
  readonly selectableStats: ReadonlySet<string>;
  readonly selectedStat: string | undefined;
  readonly onSelectStat: (statKey: string) => void;
}

interface StatRowsProps {
  readonly rows: readonly SidebarRow[];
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

/** The stat whose breakdown the row opens. */
function selectableStat(row: SidebarRow, selection: StatSelection | undefined): string | undefined {
  const stat = row.breakdown ?? undefined;
  if (stat !== undefined && selection?.selectableStats.has(stat) === true) {
    return stat;
  }
  return undefined;
}

function renderRowLabel(
  row: SidebarRow,
  stat: string | undefined,
  selection: StatSelection | undefined,
): JSX.Element | string {
  if (selection === undefined || stat === undefined) {
    return row.label;
  }
  return (
    <button
      type="button"
      className="stat-select-btn"
      aria-pressed={selection.selectedStat === stat}
      onClick={() => {
        selection.onSelectStat(stat);
      }}
    >
      {row.label}
    </button>
  );
}

/** Label, value, and change of each stat. */
function StatRows({ rows, stats, baseline, selection }: StatRowsProps): JSX.Element {
  return (
    <dl>
      {rows.map((row) => {
        const delta = statDelta(stats, baseline, row);
        const stat = selectableStat(row, selection);
        const selected = stat !== undefined && selection?.selectedStat === stat;
        return (
          <div
            key={`${row.key}:${row.label}`}
            className="stat-row"
            data-breakdown={stat}
            data-selectable={dataFlag(stat !== undefined)}
            data-selected={dataFlag(selected)}
            data-stat={row.key}
          >
            <dt data-tone={row.color?.toLowerCase()}>{renderRowLabel(row, stat, selection)}</dt>
            <dd data-negative={dataFlag(row.negative)}>
              {row.text}
              {row.note !== null && <span className="stat-note"> ({row.note})</span>}
              {delta !== undefined && <DeltaBadge delta={delta} />}
            </dd>
            {row.skill_part !== null && <dd className="stat-skill-part">{row.skill_part}</dd>}
            {row.source !== null && <dd className="stat-skill-source">from {row.source}</dd>}
          </div>
        );
      })}
    </dl>
  );
}

export { StatRows };
export type { StatSelection };
