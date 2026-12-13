// Props are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, CalcSectionView } from "../../../backend/types";
import type { CellSelection, SectionCollapse } from "../sections/CalcSectionCard";
import type { ComponentProps, JSX } from "react";
import type { BaselineStats } from "../../../stats/stat-delta";
import { CalcSections } from "../sections/CalcSections";
import { EffectLists } from "../sections/EffectLists";
import { FullDpsSkillsTable } from "./FullDpsSkillsTable";
import { StatInspector } from "../StatInspector";
import type { StatSelection } from "../../../stats/StatRows";
import { WarningList } from "../../../shared/WarningList";

interface InspectedCalcsProps {
  /** The build with the stats of the skill that the Calcs tab shows. */
  readonly build: BuildView | undefined;
  /** What the tab calculates besides the skill. */
  readonly options: ComponentProps<typeof EffectLists>["options"];
  /** Whether the skill has a minion to show. */
  readonly hasMinion: boolean;
  readonly sections: readonly CalcSectionView[];
  readonly baseline: BaselineStats | undefined;
  readonly cells: CellSelection;
  readonly selection: StatSelection;
  readonly onCollapse?: SectionCollapse | undefined;
}

const NO_ROWS = 0;
const NO_WARNINGS: readonly string[] = [];

/**
 * The lists of effects, sections, Full DPS skills, warnings, and all stats of the skill that the
 * Calcs tab shows.
 */
function InspectedCalcs({
  build,
  options,
  hasMinion,
  sections,
  baseline,
  cells,
  selection,
  onCollapse,
}: InspectedCalcsProps): JSX.Element {
  return (
    <>
      {build !== undefined && (
        <EffectLists
          strings={build.strings}
          options={options}
          hasMinion={hasMinion}
          selection={cells}
        />
      )}
      <CalcSections sections={sections} selection={cells} onCollapse={onCollapse} />
      {build !== undefined && build.full_dps_skills.length > NO_ROWS && (
        <FullDpsSkillsTable rows={build.full_dps_skills} />
      )}
      <WarningList warnings={build?.warnings ?? NO_WARNINGS} />
      <StatInspector build={build} baseline={baseline} selection={selection} />
    </>
  );
}

export { InspectedCalcs };
