// Inline handlers are idiomatic React; memoizing each select adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcsSkillTarget, GemView, SkillGroupView } from "../../../backend/types";
import type { JSX, ReactNode } from "react";
import { withKeys } from "../../with-keys";

interface CalcsSkillBarProps {
  readonly skills: readonly SkillGroupView[];
  /** Skill to calculate. `undefined` shows the main skill of the build. */
  readonly target: CalcsSkillTarget | undefined;
  readonly status: "error" | "loading" | "ready";
  readonly error: string | undefined;
  /** Selects a skill. Without a target, the tab shows the main skill. */
  readonly onChange: (target?: CalcsSkillTarget) => void;
  /** Other controls of the calculation. */
  readonly children?: ReactNode;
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

/** Numbers `1..=count`. */
function oneBased(count: number): readonly number[] {
  return Array.from({ length: count }, (_unused, index) => index + FIRST);
}

interface ActiveSkillPartInfo {
  readonly gem: GemView;
  readonly partCount: number;
}

function gemAtActiveIndex(group: SkillGroupView, index: number): GemView | undefined {
  const gemIndex = group.active_skill_gems[index];
  if (gemIndex === undefined) {
    return undefined;
  }
  return group.gems[gemIndex];
}

/** The gem and skill-specific part count for the active skill of `target` in `group`. */
function activeSkillPartInfo(
  group: SkillGroupView,
  target: CalcsSkillTarget,
): ActiveSkillPartInfo | undefined {
  const active = resolvedActiveSkill(group, target);
  if (active === undefined) {
    return undefined;
  }
  const index = active - FIRST;
  const gem = gemAtActiveIndex(group, index);
  const partCount = group.active_skill_part_counts[index];
  if (gem === undefined || partCount === undefined) {
    return undefined;
  }
  return { gem, partCount };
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

function renderSkillPartSelect(
  { gem, partCount }: ActiveSkillPartInfo,
  { target, onChange }: Pick<InspectedGroup, "onChange" | "target">,
): JSX.Element {
  const selected = target.skill_part ?? gem.skill_part ?? FIRST;
  return (
    <label>
      Skill part{" "}
      <select
        aria-label="Calcs skill part"
        value={Math.min(Math.max(selected, FIRST), partCount)}
        onChange={(event) => {
          onChange({ ...target, skill_part: Number(event.target.value) });
        }}
      >
        {oneBased(partCount).map((part) => (
          <option key={part} value={part}>
            Part {part}
          </option>
        ))}
      </select>
    </label>
  );
}

function renderTargetSelects(inspected: InspectedGroup): JSX.Element {
  const info = activeSkillPartInfo(inspected.group, inspected.target);
  return (
    <>
      {inspected.group.active_skills.length > FIRST && renderActiveSkillSelect(inspected)}
      {info !== undefined && info.partCount > FIRST && renderSkillPartSelect(info, inspected)}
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
      {props.children}
      {renderStatus(props.status, props.error)}
    </div>
  );
}

export { CalcsSkillBar };
