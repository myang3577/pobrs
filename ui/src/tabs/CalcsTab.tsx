// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import type { BuildView, StatBreakdown } from "../backend/types";
import type { BaselineStats } from "../stats/stat-delta";
import { CalcCards } from "./calcs/CalcCards";
import type { JSX } from "react";
import { StatBreakdownPanel } from "./calcs/StatBreakdownPanel";
import { StatInspector } from "./calcs/StatInspector";
import { WarningList } from "./WarningList";
import { mergedStats } from "../stats/merged-stats";
import { useStatBreakdown } from "./calcs/use-stat-breakdown";

/** Breakdown cards of the main skill, the calculation warnings, and the inspector of all stats. */
interface CalcsTabProps {
  readonly build: BuildView | undefined;
  /** Stats of the pinned comparison baseline. Stats that differ show the change. */
  readonly baseline?: BaselineStats | undefined;
  /** Monotonic revision counter that refreshes any open stat breakdown after edits. */
  readonly buildRevision: number;
  /** Backend query for opt-in modifier breakdowns. */
  readonly getStatBreakdown: (stat: string) => Promise<StatBreakdown | undefined>;
}

function CalcsTab({
  build,
  baseline,
  buildRevision,
  getStatBreakdown,
}: CalcsTabProps): JSX.Element {
  const { closeBreakdown, selectedStat, selection, state } = useStatBreakdown({
    build,
    buildRevision,
    getStatBreakdown,
  });
  return (
    <section aria-label="Calcs" className="tab-panel">
      {selectedStat !== undefined && (
        <StatBreakdownPanel
          statKey={selectedStat}
          status={state.status}
          breakdown={state.breakdown}
          error={state.error}
          onClose={closeBreakdown}
        />
      )}
      {build !== undefined && (
        <CalcCards
          game={build.game}
          stats={mergedStats(build)}
          baseline={baseline}
          selection={selection}
        />
      )}
      <WarningList warnings={build?.warnings ?? []} />
      <StatInspector build={build} baseline={baseline} selection={selection} />
    </section>
  );
}

export { CalcsTab };
export type { CalcsTabProps };
