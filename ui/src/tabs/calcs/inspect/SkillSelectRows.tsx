// Inline handlers and DOM events are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Single-option checks and 1-based indices read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, CalcsSkillTarget, SkillGroupView } from "../../../backend/types";
import type { SkillChoices, SkillChoicesUpdate } from "../../../backend/types/skill-choices";
import { CALCS_TAB_LABELS } from "./skill-select-labels";
import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import { IndexedSelectRow } from "./IndexedSelectRow";
import { IntegerStepInput } from "./IntegerStepInput";
import type { JSX } from "react";
import type { LoadGemStates } from "../../skills/group-header/SkillGroupTooltip";
import type { SkillSelectLabels } from "./skill-select-labels";
import { SocketGroupRow } from "./SocketGroupRow";
import { searchMatchAttr } from "../sections/lua-pattern";

interface SkillSelectRowsProps {
  readonly build: BuildView;
  /** Labels of the rows. `undefined` shows those of the Calcs tab. */
  readonly labels?: SkillSelectLabels | undefined;
  readonly buildRevision: number;
  readonly groupIndex: number;
  readonly choices: SkillChoices | null | undefined;
  readonly search: string;
  readonly loadGemStates?: LoadGemStates | undefined;
  readonly onSelectGroup: (target: CalcsSkillTarget) => void;
  readonly onUpdateChoices: (input: CalcsSkillChoicesInput) => Promise<boolean>;
  readonly onChoiceUpdate: (update: SkillChoicesUpdate) => Promise<boolean>;
}

function clampedSkill(group: SkillGroupView, selected: number): number {
  const count = group.active_skills.length;
  if (count === 0) {
    return 1;
  }
  return Math.min(Math.max(selected, 1), count);
}

function minesText(mines: number): string {
  if (mines === 0) {
    return "";
  }
  return String(mines);
}

/** Socket Group, Active Skill, PoE 2 Stat Set, Skill Part, Skill Stages, and Active Mines rows. */
function SkillSelectRows({
  build,
  labels = CALCS_TAB_LABELS,
  buildRevision,
  groupIndex,
  choices,
  search,
  loadGemStates,
  onSelectGroup,
  onUpdateChoices,
  onChoiceUpdate,
}: SkillSelectRowsProps): JSX.Element {
  const group = build.skills[groupIndex];
  const hasChoices = group !== undefined && choices !== null && choices !== undefined;

  return (
    <>
      <SocketGroupRow
        label={labels.socketGroup}
        build={build}
        buildRevision={buildRevision}
        groupIndex={groupIndex}
        search={search}
        loadGemStates={loadGemStates}
        onSelectGroup={onSelectGroup}
      />
      {group !== undefined && (
        <IndexedSelectRow
          label="Active Skill"
          className="calcs-select calcs-select-wide"
          options={group.active_skills}
          selected={clampedSkill(group, group.main_active_skill_calcs)}
          disabled={group.active_skills.length <= 1}
          search={search}
          onSelect={(activeSkill) => {
            void onUpdateChoices({ activeSkill, choices: {}, groupIndex });
          }}
        />
      )}
      {hasChoices && build.game === "poe2" && choices.stat_sets.length > 0 && (
        <IndexedSelectRow
          label="Stat Set"
          className="calcs-select calcs-select-wide"
          options={choices.stat_sets}
          selected={choices.stat_set}
          disabled={choices.stat_sets.length <= 1}
          search={search}
          onSelect={(stat_set) => {
            void onChoiceUpdate({ stat_set });
          }}
        />
      )}
      {hasChoices && choices.parts.length > 1 && (
        <IndexedSelectRow
          label="Skill Part"
          className="calcs-select calcs-select-part"
          options={choices.parts}
          selected={choices.part}
          disabled={false}
          search={search}
          onSelect={(skill_part) => {
            void onChoiceUpdate({ skill_part });
          }}
        />
      )}
      {hasChoices && choices.stages !== null && (
        <tr>
          <th scope="row" data-search-match={searchMatchAttr(labels.stages, search)}>
            {labels.stages}:
          </th>
          <td>
            <IntegerStepInput
              ariaLabel={labels.stages}
              value={String(choices.stages)}
              onCommit={async (value) => onChoiceUpdate({ stages: value })}
            />
          </td>
        </tr>
      )}
      {hasChoices && choices.mines !== null && labels.mines !== undefined && (
        <tr>
          <th scope="row" data-search-match={searchMatchAttr(labels.mines, search)}>
            {labels.mines}:
          </th>
          <td>
            <IntegerStepInput
              ariaLabel={labels.mines}
              value={minesText(choices.mines)}
              onCommit={async (value) => onChoiceUpdate({ mines: value })}
            />
          </td>
        </tr>
      )}
    </>
  );
}

export { SkillSelectRows };
