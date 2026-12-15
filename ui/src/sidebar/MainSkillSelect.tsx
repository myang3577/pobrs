// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, SkillGroupView } from "../backend/types";
import type { JSX } from "react";
import type { LoadGemStates } from "../tabs/skills/group-header/SkillGroupTooltip";
import { SkillGroupTooltip } from "../tabs/skills/group-header/SkillGroupTooltip";
import { useState } from "react";

interface MainSkillSelectProps {
  readonly build: BuildView;
  readonly onSelect: (mainSocketGroup: number) => void;
  /** Loads the gem states of a group for its tooltip. */
  readonly loadGemStates: LoadGemStates;
  /** Changes with each build edit, so the tooltip loads again. */
  readonly buildRevision: number;
}

const FIRST_GROUP = 1;
const NONE = 0;

/**
 * The name of a group in the list (`displayLabel` of upstream `CalcSetup.lua`): its label, else
 * the enabled active gems, else `<No active skills>`.
 */
function displayLabel(group: SkillGroupView): string {
  if (group.label !== null && group.label.trim() !== "") {
    return group.label;
  }
  const gems = group.gems.filter((gem) => gem.enabled && !gem.is_support);
  if (gems.length === NONE) {
    return "<No active skills>";
  }
  return gems.map((gem) => gem.name_spec).join(", ");
}

function mainSkillOptions(
  skills: BuildView["skills"],
): readonly { readonly value: string; readonly label: string }[] {
  if (skills.length === NONE) {
    return [{ label: "<No skills added yet>", value: String(FIRST_GROUP) }];
  }
  return skills.map((group, index) => ({
    label: displayLabel(group),
    value: String(index + FIRST_GROUP),
  }));
}

/** The main group, as the calculation uses it: the last group for a number past the list. */
function mainGroupIndex(build: BuildView): number {
  return (
    Math.max(Math.min(build.main_socket_group, build.skills.length), FIRST_GROUP) - FIRST_GROUP
  );
}

/**
 * "Main Skill:" over the list of the socket groups, as upstream `Build.lua`. A hover shows the
 * tooltip of the selected group.
 */
function MainSkillSelect({
  build,
  onSelect,
  loadGemStates,
  buildRevision,
}: MainSkillSelectProps): JSX.Element {
  const [hovered, setHovered] = useState(false);
  const groupIndex = mainGroupIndex(build);
  const group = build.skills[groupIndex];
  return (
    <div
      className="main-skill-field"
      onMouseEnter={() => {
        setHovered(true);
      }}
      onMouseLeave={() => {
        setHovered(false);
      }}
    >
      <label className="main-skill-label">
        <span>Main Skill:</span>
        <select
          aria-label="Main skill"
          value={String(groupIndex + FIRST_GROUP)}
          onChange={(event) => {
            onSelect(Number(event.target.value));
          }}
        >
          {mainSkillOptions(build.skills).map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      </label>
      {hovered && group !== undefined && (
        <SkillGroupTooltip
          group={group}
          groupIndex={groupIndex}
          buildRevision={buildRevision}
          loadGemStates={loadGemStates}
        />
      )}
    </div>
  );
}

export { MainSkillSelect };
