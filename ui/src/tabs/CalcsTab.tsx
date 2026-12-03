// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import type { BaselineStats } from "../stats/stat-delta";
import type { BuildView } from "../backend/types";
import { CalcCards } from "./calcs/CalcCards";
import type { JSX } from "react";
import { StatInspector } from "./calcs/StatInspector";
import { WarningList } from "./WarningList";
import { mergedStats } from "../stats/merged-stats";

/** Breakdown cards of the main skill, the calculation warnings, and the inspector of all stats. */
interface CalcsTabProps {
  readonly build: BuildView | undefined;
  /** Stats of the pinned comparison baseline. Stats that differ show the change. */
  readonly baseline?: BaselineStats | undefined;
}

function CalcsTab({ build, baseline }: CalcsTabProps): JSX.Element {
  return (
    <section aria-label="Calcs" className="tab-panel">
      {build !== undefined && (
        <CalcCards game={build.game} stats={mergedStats(build)} baseline={baseline} />
      )}
      <WarningList warnings={build?.warnings ?? []} />
      <StatInspector build={build} baseline={baseline} />
    </section>
  );
}

export { CalcsTab };
export type { CalcsTabProps };
