// Inline handlers are idiomatic React; memoizing each select adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcsSkillTarget, SkillGroupView } from "../../../backend/types";
import type { JSX, ReactNode } from "react";
import type { CalcsSkillChoicesInput } from "../../../backend/types/calcs";
import { SkillChoiceControls } from "../../../shared/skill-choices/SkillChoiceControls";
import type { SkillChoices } from "../../../backend/types/skill-choices";
import { withKeys } from "../../../shared/with-keys";

interface CalcsSkillBarProps {
  readonly skills: readonly SkillGroupView[];
  /** Skill to calculate. `undefined` shows the main skill of the build. */
  readonly target: CalcsSkillTarget | undefined;
  /** Choices of the skill of `target`, once it is calculated. */
  readonly choices: SkillChoices | null | undefined;
  readonly status: "error" | "loading" | "ready";
  readonly error: string | undefined;
  /** Selects a skill. Without a target, the tab shows the main skill. */
  readonly onChange: (target?: CalcsSkillTarget) => void;
  /** Changes the choices of the Calcs tab. */
  readonly onUpdate: (input: CalcsSkillChoicesInput) => Promise<boolean>;
  /** Other controls of the calculation. */
  readonly children?: ReactNode;
}

/** The group that the bar inspects, with its position in the active skill set. */
interface InspectedGroup {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly onUpdate: CalcsSkillBarProps["onUpdate"];
}

const MAIN_SKILL = "main";
const FIRST = 1;
const NONE = 0;

/** The 1-based active skill that the saved number `selected` selects. */
function clampedSkill(group: SkillGroupView, selected: number): number | undefined {
  const count = group.active_skills.length;
  if (count === NONE) {
    return undefined;
  }
  return Math.min(Math.max(selected, FIRST), count);
}

function groupName(group: SkillGroupView): string {
  if (group.label !== null && group.label !== "") {
    return group.label;
  }
  const active = clampedSkill(group, group.main_active_skill);
  if (active !== undefined) {
    const activeName = group.active_skills[active - FIRST];
    if (activeName !== undefined) {
      return activeName;
    }
  }
  const [firstGem] = group.gems;
  return firstGem?.name_spec ?? "Empty";
}

function groupOptionLabel(group: SkillGroupView, index: number): string {
  const label = `${index + FIRST}: ${groupName(group)}`;
  if (group.enabled) {
    return label;
  }
  return `${label} (disabled)`;
}

function renderActiveSkillSelect({ group, groupIndex, onUpdate }: InspectedGroup): JSX.Element {
  return (
    <label>
      Active skill{" "}
      <select
        aria-label="Calcs active skill"
        value={clampedSkill(group, group.main_active_skill_calcs) ?? FIRST}
        onChange={(event) => {
          void onUpdate({ activeSkill: Number(event.target.value), choices: {}, groupIndex });
        }}
      >
        {withKeys(group.active_skills, (name) => name).map(({ item, key }, offset) => (
          <option key={key} value={offset + FIRST}>
            {item}
          </option>
        ))}
      </select>
    </label>
  );
}

function renderTargetSelects(
  inspected: InspectedGroup,
  choices: CalcsSkillBarProps["choices"],
): JSX.Element {
  const { group, groupIndex, onUpdate } = inspected;
  return (
    <>
      {group.active_skills.length > FIRST && renderActiveSkillSelect(inspected)}
      {choices && (
        <SkillChoiceControls
          choices={choices}
          name="Calcs skill"
          showLabels
          onChange={async (update) => onUpdate({ choices: update, groupIndex })}
        />
      )}
    </>
  );
}

function renderStatus(
  status: CalcsSkillBarProps["status"],
  error: string | undefined,
): JSX.Element {
  return (
    <>
      {status === "loading" && (
        <span className="muted" role="status">
          Calculating…
        </span>
      )}
      {status === "error" && (
        <p className="error" role="alert">
          {error ?? "Failed to calculate the skill."}
        </p>
      )}
    </>
  );
}

function inspectedGroup(props: CalcsSkillBarProps): InspectedGroup | undefined {
  const { skills, target, onUpdate } = props;
  const groupIndex = target?.group_index;
  if (groupIndex === undefined) {
    return undefined;
  }
  const group = skills[groupIndex];
  if (group === undefined) {
    return undefined;
  }
  return { group, groupIndex, onUpdate };
}

function selectGroup(value: string, onChange: CalcsSkillBarProps["onChange"]): void {
  if (value === MAIN_SKILL) {
    onChange();
  } else {
    onChange({ group_index: Number(value) });
  }
}

/**
 * Selects the skill group that the Calcs tab calculates, and the choices about its skill. The build
 * saves the choices apart from those of the main output.
 */
function CalcsSkillBar(props: CalcsSkillBarProps): JSX.Element {
  const inspected = inspectedGroup(props);
  return (
    <div className="calcs-skill-bar" role="group" aria-label="Calcs skill">
      <label>
        Skill group{" "}
        <select
          aria-label="Calcs skill group"
          value={inspected?.groupIndex ?? MAIN_SKILL}
          onChange={(event) => {
            selectGroup(event.target.value, props.onChange);
          }}
        >
          <option value={MAIN_SKILL}>Main Skill</option>
          {withKeys(props.skills, groupName).map(({ item, key }, index) => (
            <option key={key} value={index}>
              {groupOptionLabel(item, index)}
            </option>
          ))}
        </select>
      </label>
      {inspected !== undefined && renderTargetSelects(inspected, props.choices)}
      {props.children}
      {renderStatus(props.status, props.error)}
    </div>
  );
}

export { CalcsSkillBar };
