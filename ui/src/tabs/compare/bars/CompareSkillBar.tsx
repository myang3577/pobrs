// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// 1-based positions read clearer as literals. Short ternaries pick labels and placeholders.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

// The options of the skill list are new on each render, as the skills of the build change.
/* oxlint-disable react-perf/jsx-no-new-array-as-prop */

import type { BuildView, ComparedEdit } from "../../../backend/types";
import { HeaderSelect } from "../../../header/HeaderSelect";
import type { JSX } from "react";
import { SkillChoiceControls } from "../../../shared/skill-choices/SkillChoiceControls";
import { numberedOptions } from "../../../shared/skill-choices/numbered-options";

interface CompareSkillBarProps {
  readonly build: BuildView;
  readonly onEdit: (edit: ComparedEdit) => Promise<boolean>;
}

function groupLabel(group: BuildView["skills"][number], index: number): string {
  const label = group.label?.trim() ?? "";
  const title = label === "" ? (group.gems[0]?.name_spec ?? `Group ${index + 1}`) : label;
  return group.slot === null || group.slot === "" ? title : `${title} (${group.slot})`;
}

/** The main skill of the compared build: its socket group, active skill, and choices. */
function CompareSkillBar({ build, onEdit }: CompareSkillBarProps): JSX.Element {
  const groupIndex = Math.min(build.main_socket_group, build.skills.length) - 1;
  const group = build.skills[groupIndex];
  const activeCount = group?.active_skills.length ?? 0;
  const active = Math.min(Math.max(group?.main_active_skill ?? 1, 1), activeCount);
  return (
    <div className="compare-bar" role="group" aria-label="Compared build main skill">
      <HeaderSelect
        label="Skill:"
        ariaLabel="Compared main skill"
        disabled={build.skills.length === 0}
        value={build.skills.length === 0 ? "" : String(build.main_socket_group)}
        options={
          build.skills.length === 0
            ? [{ label: "None", value: "" }]
            : build.skills.map((skill, index) => ({
                label: groupLabel(skill, index),
                value: String(index + 1),
              }))
        }
        onChange={(value) => {
          void onEdit({ group: Number(value), kind: "main_socket_group" });
        }}
      />
      {group !== undefined && activeCount > 1 && (
        <HeaderSelect
          label="Active skill"
          hideLabel
          ariaLabel="Compared main active skill"
          value={String(active)}
          options={numberedOptions(group.active_skills)}
          onChange={(value) => {
            void onEdit({
              active_skill: Number(value),
              group_index: groupIndex,
              kind: "main_active_skill",
            });
          }}
        />
      )}
      {build.skill_choices !== null && (
        <SkillChoiceControls
          choices={build.skill_choices}
          name="Compared skill"
          showLabels
          onChange={async (choices) => onEdit({ choices, kind: "main_skill" })}
        />
      )}
    </div>
  );
}

export { CompareSkillBar };
