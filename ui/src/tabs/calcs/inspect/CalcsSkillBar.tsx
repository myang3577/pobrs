// Inline handlers are idiomatic React; memoizing each select adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcsSkillTarget, SkillGroupView } from "../../../backend/types";
import type { JSX } from "react";
import { SkillChoiceControls } from "../../../shared/skill-choices/SkillChoiceControls";
import type { SkillChoices } from "../../../backend/types/skill-choices";
import { withKeys } from "../../with-keys";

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
}

/** The group that the bar inspects, with its position in the active skill set. */
interface InspectedGroup {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly target: CalcsSkillTarget;
  readonly onChange: (target: CalcsSkillTarget) => void;
}

const MAIN_SKILL = "main";
const FIRST = 1;
const NONE = 0;

/** Effective 1-based active skill index: explicit override validated strictly, omitted clamped. */
function resolvedActiveSkill(group: SkillGroupView, target?: CalcsSkillTarget): number | undefined {
  const count = group.active_skills.length;
  if (count === NONE) {
    return undefined;
  }
  const explicit = target?.active_skill;
  if (explicit !== undefined) {
    if (explicit < FIRST || explicit > count) {
      return undefined;
    }
    return explicit;
  }
  return Math.min(Math.max(group.main_active_skill, FIRST), count);
}

function groupName(group: SkillGroupView): string {
  if (group.label !== null && group.label !== "") {
    return group.label;
  }
  const active = resolvedActiveSkill(group);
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

function renderActiveSkillSelect({
  group,
  groupIndex,
  target,
  onChange,
}: InspectedGroup): JSX.Element {
  return (
    <label>
      Active skill{" "}
      <select
        aria-label="Calcs active skill"
        value={resolvedActiveSkill(group, target) ?? FIRST}
        onChange={(event) => {
          onChange({ active_skill: Number(event.target.value), group_index: groupIndex });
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
  const { group, onChange, target } = inspected;
  return (
    <>
      {group.active_skills.length > FIRST && renderActiveSkillSelect(inspected)}
      {choices && (
        <SkillChoiceControls
          choices={choices}
          name="Calcs skill"
          onChange={async (update) => {
            await Promise.resolve();
            onChange({ ...target, ...update });
            return true;
          }}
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
  const { skills, target, onChange } = props;
  const groupIndex = target?.group_index;
  if (target === undefined || groupIndex === undefined) {
    return undefined;
  }
  const group = skills[groupIndex];
  if (group === undefined) {
    return undefined;
  }
  return { group, groupIndex, onChange, target };
}

function selectGroup(value: string, onChange: CalcsSkillBarProps["onChange"]): void {
  if (value === MAIN_SKILL) {
    onChange();
  } else {
    onChange({ group_index: Number(value) });
  }
}

/**
 * Selects the skill group, the active skill, and its choices that the Calcs tab calculates. The
 * selection does not change the build.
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
      {renderStatus(props.status, props.error)}
    </div>
  );
}

export { CalcsSkillBar };
