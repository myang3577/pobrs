// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, CalcSectionView } from "../../../backend/types";
import type { BaselineStats } from "../../../stats/stat-delta";
import { CalcSections } from "../sections/CalcSections";
import type { CellSelection } from "../sections/CalcSectionCard";
import { FullDpsSkillsTable } from "./FullDpsSkillsTable";
import type { JSX } from "react";
import { StatInspector } from "../StatInspector";
import type { StatSelection } from "../../../stats/StatRows";
import { WarningList } from "../../WarningList";

interface InspectedCalcsProps {
  /** The build with the stats of the skill that the Calcs tab shows. */
  readonly build: BuildView | undefined;
  readonly sections: readonly CalcSectionView[];
  readonly baseline: BaselineStats | undefined;
  readonly cells: CellSelection;
  readonly selection: StatSelection;
}

const NO_ROWS = 0;
const NO_WARNINGS: readonly string[] = [];

/** Sections, Full DPS skills, warnings, and all stats of the skill that the Calcs tab shows. */
function InspectedCalcs({
  build,
  sections,
  baseline,
  cells,
  selection,
}: InspectedCalcsProps): JSX.Element {
  return (
    <>
      <CalcSections sections={sections} selection={cells} />
      {build !== undefined && build.full_dps_skills.length > NO_ROWS && (
        <FullDpsSkillsTable rows={build.full_dps_skills} />
      )}
      <WarningList warnings={build?.warnings ?? NO_WARNINGS} />
      <StatInspector build={build} baseline={baseline} selection={selection} />
    </>
  );
}

export { InspectedCalcs };
