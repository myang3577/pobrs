// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BaselineStats } from "../../../stats/stat-delta";
import type { BuildView } from "../../../backend/types";
import { CalcCards } from "../cards/CalcCards";
import { FullDpsSkillsTable } from "./FullDpsSkillsTable";
import type { JSX } from "react";
import { StatInspector } from "../StatInspector";
import type { StatSelection } from "../../../stats/StatRows";
import { WarningList } from "../../WarningList";
import { mergedStats } from "../../../stats/merged-stats";

interface InspectedCalcsProps {
  /** The build with the stats of the skill that the Calcs tab shows. */
  readonly build: BuildView | undefined;
  readonly baseline: BaselineStats | undefined;
  readonly selection: StatSelection;
}

const NO_ROWS = 0;
const NO_WARNINGS: readonly string[] = [];

/** Cards, Full DPS skills, warnings, and all stats of the skill that the Calcs tab shows. */
function InspectedCalcs({ build, baseline, selection }: InspectedCalcsProps): JSX.Element {
  return (
    <>
      {build !== undefined && (
        <CalcCards
          game={build.game}
          stats={mergedStats(build)}
          baseline={baseline}
          selection={selection}
        />
      )}
      {build !== undefined && build.full_dps_skills.length > NO_ROWS && (
        <FullDpsSkillsTable rows={build.full_dps_skills} />
      )}
      <WarningList warnings={build?.warnings ?? NO_WARNINGS} />
      <StatInspector build={build} baseline={baseline} selection={selection} />
    </>
  );
}

export { InspectedCalcs };
