// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Null renders nothing, and one option is no choice, which read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { SkillGroupView, UpdateSkillGroupInput } from "../../../backend/types";
import type { JSX } from "react";
import { activeSkillOptions } from "./active-skills";

interface ActiveSkillSelectProps {
  readonly group: SkillGroupView;
  readonly groupIndex: number;
  readonly groupTitle: string;
  readonly onUpdateGroup: (input: UpdateSkillGroupInput) => Promise<boolean>;
}

/** The main active skill of a group that has more than one. */
function ActiveSkillSelect({
  group,
  groupIndex,
  groupTitle,
  onUpdateGroup,
}: ActiveSkillSelectProps): JSX.Element | null {
  const activeOptions = activeSkillOptions(group);
  if (activeOptions.length <= 1) {
    return null;
  }
  return (
    <label className="gem-field">
      Active{" "}
      <select
        aria-label={`Main active skill of ${groupTitle}`}
        value={group.main_active_skill}
        onChange={(event) => {
          void onUpdateGroup({ groupIndex, mainActiveSkill: Number(event.target.value) });
        }}
      >
        {activeOptions.map((option) => (
          <option key={option.index} value={option.index}>
            {option.index}: {option.label}
          </option>
        ))}
      </select>
    </label>
  );
}

export { ActiveSkillSelect };
