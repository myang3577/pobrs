import type { BuildView, IpcClient, ViewStateChange } from "../backend/types";
import type { BaselineStats } from "../stats/stat-delta";
import { CalcsOptions } from "./calcs/sections/CalcsOptions";
import { CalcsSkillBar } from "./calcs/inspect/CalcsSkillBar";
import { CellBreakdownPanel } from "./calcs/sections/CellBreakdownPanel";
import { InspectedCalcs } from "./calcs/inspect/InspectedCalcs";
import type { JSX } from "react";
import type { SkillChoiceEdits } from "../shared/skill-choices/skill-choice-edits";
import { StatBreakdownPanel } from "./calcs/StatBreakdownPanel";
import { useCalcsTab } from "./calcs/use-calcs-tab";

/**
 * The calculation of the main skill or another selected skill in the sections of upstream, the
 * calculation warnings, and the inspector of all stats.
 */
interface CalcsTabProps {
  readonly build: BuildView | undefined;
  /** Stats of the pinned comparison baseline. Stats that differ show the change. */
  readonly baseline?: BaselineStats | undefined;
  /** Monotonic revision counter that refreshes any open stat breakdown after edits. */
  readonly buildRevision: number;
  /** Backend query for opt-in modifier breakdowns. */
  readonly getStatBreakdown: IpcClient["getStatBreakdown"];
  /** Backend query that calculates the build for the tab. */
  readonly inspectCalcs: IpcClient["inspectCalcs"];
  /** Changes the choices of the Calcs tab about a skill. */
  readonly onUpdateChoices: SkillChoiceEdits["handleUpdateCalcsSkillChoices"];
  /** Stat whose breakdown is open. */
  readonly selectedStat: string | undefined;
  /** Increments when external navigation (e.g. Sidebar) resets Calcs to Main Skill. */
  readonly targetResetCount?: number | undefined;
  /** Selects a stat. Without a stat, it closes the breakdown. */
  readonly onSelectedStatChange: (stat?: string) => void;
  /** Keeps the skill, the options, and the collapsed sub-sections in the build for a save. */
  readonly onSetViewState?: ((change: ViewStateChange) => unknown) | undefined;
}

function CalcsTab(props: CalcsTabProps): JSX.Element {
  const { build, baseline, onUpdateChoices } = props;
  const { breakdown, cells, closeCell, handleCollapse, inspected, options, setOptions } =
    useCalcsTab(props);
  const { closeBreakdown, selection, state } = breakdown;
  const { setTarget } = inspected;
  return (
    <section aria-label="Calcs" className="tab-panel">
      {build?.evaluated === true && (
        <CalcsSkillBar
          skills={build.skills}
          target={inspected.target}
          choices={inspected.build?.skill_choices}
          status={inspected.status}
          error={inspected.error}
          onChange={setTarget}
          onUpdate={onUpdateChoices}
        >
          <CalcsOptions values={options} hasMinion={inspected.hasMinion} onChange={setOptions} />
        </CalcsSkillBar>
      )}
      {selection.selectedStat !== undefined && (
        <StatBreakdownPanel
          statKey={selection.selectedStat}
          status={state.status}
          breakdown={state.breakdown}
          error={state.error}
          onClose={closeBreakdown}
        />
      )}
      {inspected.cellBreakdown !== undefined && (
        <CellBreakdownPanel breakdown={inspected.cellBreakdown} onClose={closeCell} />
      )}
      {(build === undefined || inspected.build !== undefined) && (
        <InspectedCalcs
          build={inspected.build}
          options={options}
          hasMinion={inspected.hasMinion}
          sections={inspected.sections}
          baseline={baseline}
          cells={cells}
          selection={selection}
          onCollapse={handleCollapse}
        />
      )}
    </section>
  );
}

export { CalcsTab };
export type { CalcsTabProps };
