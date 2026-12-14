// Left column of the Skills tab: Skill set selector, Socket Groups list, Usage Tips, Gem Options.

import type { BuildView, Game, IpcClient, NamedSetSummary } from "../../../backend/types";
import type { BuildEdits } from "../../../state/edits/use-build-edits";
import { BuildSetControls } from "../../sets/BuildSetControls";
import type { GemOptions } from "../../../backend/types/gems";
import { GemOptionsSection } from "../options/GemOptionsSection";
import type { JSX } from "react";
import type { SkillsTabState } from "./use-skills-tab";
import { SocketGroupList } from "./SocketGroupList";
import { UsageTips } from "./UsageTips";

const DEFAULT_SKILL_SET = 1;
const EMPTY_SETS: readonly NamedSetSummary[] = [];

interface SkillsSideColumnProps {
  readonly build: BuildView | undefined;
  readonly game: Game;
  readonly buildRevision: number;
  readonly options: GemOptions;
  readonly edits: BuildEdits;
  readonly tab: SkillsTabState;
  readonly getSkillGroupGemStates: IpcClient["getSkillGroupGemStates"];
}

function SkillsSideColumn({
  build,
  game,
  buildRevision,
  options,
  edits,
  tab,
  getSkillGroupGemStates,
}: SkillsSideColumnProps): JSX.Element {
  return (
    <div className="skills-side">
      <BuildSetControls
        kind="skill_set"
        label="Skill set:"
        sets={build?.skill_sets ?? EMPTY_SETS}
        active={build?.active_skill_set ?? DEFAULT_SKILL_SET}
        onSelect={edits.handleSetActiveSkillSet}
        edits={edits}
      />
      <SocketGroupList
        build={build}
        game={game}
        buildRevision={buildRevision}
        selectedIndex={tab.selectedIndex}
        loadGemStates={getSkillGroupGemStates}
        onSelect={tab.handleSelect}
        onNewGroup={tab.handleNewGroup}
        onDeleteGroup={tab.handleDeleteGroup}
        onDeleteAll={tab.handleDeleteAll}
        onMoveGroup={tab.handleMoveGroup}
        onToggleGroup={edits.handleToggleGroup}
        onSetMain={edits.handleSetMainSocketGroup}
        onSetFullDps={edits.handleSetSkillGroupFullDps}
      />
      <UsageTips />
      {build !== undefined && (
        <GemOptionsSection game={game} options={options} onChange={edits.handleSetGemOptions} />
      )}
    </div>
  );
}

export { SkillsSideColumn };
