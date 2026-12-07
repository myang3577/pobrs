// Inline handlers are idiomatic React; memoizing each button adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { capState, isNegativeStat, resolvedKey, rowLabel, statText, statTooltip } from "./stat-row";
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
  /** Render opted-in large values with compact K / M / B suffixes and full exact tooltips. */
  readonly compact?: boolean | undefined;
}

interface RowLabelInput {
  readonly key: string;
  readonly label: string;
  readonly selected: boolean;
}

function dataFlag(active: boolean): "true" | undefined {
  if (active) {
    return "true";
  }
  return undefined;
}

function renderRowLabel(
  input: RowLabelInput,
  selection: StatSelection | undefined,
): JSX.Element | string {
  if (selection === undefined || !selection.selectableStats.has(input.key)) {
    return input.label;
  }
  return (
    <button
      type="button"
      className="stat-select-btn"
      aria-pressed={input.selected}
      onClick={() => {
        selection.onSelectStat(input.key);
      }}
    >
      {input.label}
    </button>
  );
}

/** Label and value of each stat. A resistance shows its overcap, and a pool its unreserved part. */
function StatRows({
  rows,
  stats,
  baseline,
  selection,
  compact = false,
}: StatRowsProps): JSX.Element {
  return (
    <dl>
      {rows.map((stat) => {
        const delta = statDelta(stats, baseline, resolvedKey(stats, stat));
        const selectable = selection !== undefined && selection.selectableStats.has(stat.key);
        const selected = selectable && selection.selectedStat === stat.key;
        const label = rowLabel(stats, stat);
        return (
          <div
            key={stat.key}
            className="stat-row"
            data-resist={dataFlag(stat.resist === true)}
            data-selectable={dataFlag(selectable)}
            data-selected={dataFlag(selected)}
            data-stat={stat.key}
            data-tone={stat.tone}
          >
            <dt data-tone={stat.tone}>
              {renderRowLabel({ key: stat.key, label, selected }, selection)}
            </dt>
            <dd
              data-cap={capState(stats, stat)}
              data-negative={dataFlag(isNegativeStat(stats, stat))}
              title={statTooltip(stats, stat, compact)}
            >
              {statText(stats, stat, compact)}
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
