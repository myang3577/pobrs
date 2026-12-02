// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import type { BuildView } from "../backend/types";
import { CalcCards } from "./calcs/CalcCards";
import type { JSX } from "react";
import { StatInspector } from "./calcs/StatInspector";
import { WarningList } from "./WarningList";

/** Breakdown cards of the main skill, the calculation warnings, and the inspector of all stats. */
function CalcsTab({ build }: { readonly build: BuildView | undefined }): JSX.Element {
  return (
    <section aria-label="Calcs" className="tab-panel">
      {build !== undefined && <CalcCards game={build.game} stats={build.stats} />}
      <WarningList warnings={build?.warnings ?? []} />
      <StatInspector build={build} />
    </section>
  );
}

export { CalcsTab };
