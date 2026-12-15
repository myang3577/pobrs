// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// 1-based positions and one option, which is no choice, read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, IpcClient, SkillGroupView } from "../../backend/types";
import type { BuildEdits } from "../../state/edits/use-build-edits";
import { HeaderSelect } from "../../header/HeaderSelect";
import type { JSX } from "react";
import type { MonsterLibrary } from "../../backend/types/skill-choices";
import { MonsterLibraryModal } from "./monster-library/MonsterLibraryModal";
import { SkillChoiceControls } from "./SkillChoiceControls";
import { numberedOptions } from "./numbered-options";
import { useState } from "react";

interface MainSkillChoicesProps {
  readonly build: BuildView;
  readonly edits: BuildEdits;
  readonly listMonsters: IpcClient["listMonsters"];
}

/** The main skill group and its index. The calculation uses the last group for a high index. */
function mainGroup(build: BuildView): { group: SkillGroupView; groupIndex: number } | undefined {
  const groupIndex = Math.min(build.main_socket_group, build.skills.length) - 1;
  const group = build.skills[groupIndex];
  if (group === undefined) {
    return undefined;
  }
  return { group, groupIndex };
}

function libraryIds(build: BuildView, library: MonsterLibrary): readonly string[] {
  if (library === "beasts") {
    return build.beast_companions;
  }
  return build.spectres;
}

/**
 * The choices of the main skill, like the skill controls of upstream `Build.lua`: the active skill
 * list, disabled with one skill, and the other choices, all without labels.
 */
function MainSkillChoices({
  build,
  edits,
  listMonsters,
}: MainSkillChoicesProps): JSX.Element | undefined {
  const [library, setLibrary] = useState<MonsterLibrary>();
  const main = mainGroup(build);
  if (main === undefined) {
    return undefined;
  }
  const { group, groupIndex } = main;
  const active = Math.min(Math.max(group.main_active_skill, 1), group.active_skills.length);
  return (
    <div className="skill-choices" role="group" aria-label="Main skill choices">
      {group.active_skills.length > 0 && (
        <HeaderSelect
          label="Active Skill"
          hideLabel
          ariaLabel="Main active skill"
          disabled={group.active_skills.length <= 1}
          value={String(active)}
          options={numberedOptions(group.active_skills)}
          onChange={(value) => {
            void edits.handleUpdateSkillGroup({ groupIndex, mainActiveSkill: Number(value) });
          }}
        />
      )}
      {build.skill_choices !== null && (
        <SkillChoiceControls
          choices={build.skill_choices}
          name="Main skill"
          showLabels={false}
          onChange={edits.handleUpdateMainSkillChoices}
          onOpenLibrary={setLibrary}
        />
      )}
      {library !== undefined && (
        <MonsterLibraryModal
          game={build.game}
          library={library}
          ids={libraryIds(build, library)}
          listMonsters={listMonsters}
          onSave={async (ids) => edits.handleSetMonsterLibrary(library, ids)}
          onClose={() => {
            setLibrary(undefined);
          }}
        />
      )}
    </div>
  );
}

export { MainSkillChoices };
