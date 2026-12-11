import type { BuildView, IpcClient } from "../backend/types";
import type { BaselineStats } from "../stats/stat-delta";
import { CalcsSkillBar } from "./calcs/inspect/CalcsSkillBar";
import { InspectedCalcs } from "./calcs/inspect/InspectedCalcs";
import type { JSX } from "react";
import type { SkillChoiceEdits } from "../shared/skill-choices/skill-choice-edits";
import { StatBreakdownPanel } from "./calcs/StatBreakdownPanel";
import { useCalcsInspect } from "./calcs/inspect/use-calcs-inspect";
import { useStatBreakdown } from "./calcs/use-stat-breakdown";

/**
 * Breakdown cards of the main skill or another selected skill, the calculation warnings, and the
 * inspector of all stats.
 */
interface CalcsTabProps {
  readonly build: BuildView | undefined;
  /** Stats of the pinned comparison baseline. Stats that differ show the change. */
  readonly baseline?: BaselineStats | undefined;
  /** Monotonic revision counter that refreshes any open stat breakdown after edits. */
  readonly buildRevision: number;
  /** Backend query for opt-in modifier breakdowns. */
  readonly getStatBreakdown: IpcClient["getStatBreakdown"];
  /** Backend query that calculates the build with another main skill. */
  readonly inspectCalcs: IpcClient["inspectCalcs"];
  /** Changes the choices of the Calcs tab about a skill. */
  readonly onUpdateChoices: SkillChoiceEdits["handleUpdateCalcsSkillChoices"];
  /** Stat whose breakdown is open. */
  readonly selectedStat: string | undefined;
  /** Increments when external navigation (e.g. Sidebar) resets Calcs to Main Skill. */
  readonly targetResetCount?: number | undefined;
  /** Selects a stat. Without a stat, it closes the breakdown. */
  readonly onSelectedStatChange: (stat?: string) => void;
}

function CalcsTab({
  build,
  baseline,
  buildRevision,
  getStatBreakdown,
  inspectCalcs,
  onUpdateChoices,
  selectedStat,
  targetResetCount,
  onSelectedStatChange,
}: CalcsTabProps): JSX.Element {
  const inspected = useCalcsInspect({ build, buildRevision, inspectCalcs, targetResetCount });
  const { setTarget } = inspected;
  const { closeBreakdown, selection, state } = useStatBreakdown({
    build,
    buildRevision,
    getStatBreakdown,
    onSelectedStatChange,
    selectedStat,
    target: inspected.target,
  });
  const showInspected = build === undefined || inspected.build !== undefined;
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
        />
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
      {showInspected && (
        <InspectedCalcs build={inspected.build} baseline={baseline} selection={selection} />
      )}
    </section>
  );
}

export { CalcsTab };
export type { CalcsTabProps };
