// Inline handlers are idiomatic React; memoizing each select adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcsSkillTarget, GemView, SkillGroupView } from "../../../backend/types";
import type { JSX } from "react";
import { withKeys } from "../../with-keys";

interface CalcsSkillBarProps {
  readonly skills: readonly SkillGroupView[];
  /** Skill to calculate. `undefined` shows the main skill of the build. */
  readonly target: CalcsSkillTarget | undefined;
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

function groupName(group: SkillGroupView): string {
  if (group.label !== null && group.label !== "") {
    return group.label;
  }
  const [firstGem] = group.gems;
  return group.active_skills[group.main_active_skill - FIRST] ?? firstGem?.name_spec ?? "Empty";
}

function groupOptionLabel(group: SkillGroupView, index: number): string {
  const label = `${index + FIRST}: ${groupName(group)}`;
  if (group.enabled) {
    return label;
  }
  return `${label} (disabled)`;
}

/** Numbers `1..=count`. */
function oneBased(count: number): readonly number[] {
  return Array.from({ length: count }, (_unused, index) => index + FIRST);
}

/** The gem that grants the active skill of `target` in `group`. */
function activeGem(group: SkillGroupView, target: CalcsSkillTarget): GemView | undefined {
  const active = target.active_skill ?? group.main_active_skill;
  const gemIndex = group.active_skill_gems[active - FIRST];
  if (gemIndex === undefined) {
    return undefined;
  }
  return group.gems[gemIndex];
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
        value={target.active_skill ?? group.main_active_skill}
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

function renderSkillPartSelect(
  gem: GemView,
  { target, onChange }: Pick<InspectedGroup, "onChange" | "target">,
): JSX.Element {
  const selected = target.skill_part ?? gem.skill_part ?? FIRST;
  return (
    <label>
      Skill part{" "}
      <select
        aria-label="Calcs skill part"
        value={Math.min(Math.max(selected, FIRST), gem.part_count)}
        onChange={(event) => {
          onChange({ ...target, skill_part: Number(event.target.value) });
        }}
      >
        {oneBased(gem.part_count).map((part) => (
          <option key={part} value={part}>
            Part {part}
          </option>
        ))}
      </select>
    </label>
  );
}

function renderTargetSelects(inspected: InspectedGroup): JSX.Element {
  const gem = activeGem(inspected.group, inspected.target);
  return (
    <>
      {inspected.group.active_skills.length > FIRST && renderActiveSkillSelect(inspected)}
      {gem !== undefined && gem.part_count > FIRST && renderSkillPartSelect(gem, inspected)}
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
 * Selects the skill group, active skill, and skill part that the Calcs tab calculates. The
 * selection does not change the main skill of the build.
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
      {inspected !== undefined && renderTargetSelects(inspected)}
      {renderStatus(props.status, props.error)}
    </div>
  );
}

export { CalcsSkillBar };
