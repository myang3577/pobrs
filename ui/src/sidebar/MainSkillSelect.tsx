// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView } from "../backend/types";
import { HeaderSelect } from "../header/HeaderSelect";
import type { JSX } from "react";

interface MainSkillSelectProps {
  readonly build: BuildView;
  readonly onSelect: (mainSocketGroup: number) => void;
}

function skillOptionLabel(group: BuildView["skills"][number], index: number): string {
  let title = group.gems[0]?.name_spec ?? `Group ${index + 1}`;
  // A blank label shows the skill, as upstream's `displayLabel` (`CalcSetup.lua:1990-2001`).
  if (group.label !== null && group.label.trim() !== "") {
    title = group.label;
  }
  if (group.slot !== null && group.slot !== "") {
    return `${title} (${group.slot})`;
  }
  return title;
}

function mainSkillOptions(
  skills: BuildView["skills"],
): readonly { value: string; label: string }[] {
  if (skills.length === 0) {
    return [{ label: "None", value: "" }];
  }
  return skills.map((group, index) => ({
    label: skillOptionLabel(group, index),
    value: String(index + 1),
  }));
}

function mainSkillValue(skills: BuildView["skills"], mainSocketGroup: number): string {
  if (skills.length === 0) {
    return "";
  }
  return String(mainSocketGroup);
}

/** The main socket group selector under the sidebar tabs, like upstream `Build.lua`. */
function MainSkillSelect({ build, onSelect }: MainSkillSelectProps): JSX.Element {
  return (
    <HeaderSelect
      label="Main Skill"
      ariaLabel="Main skill"
      disabled={build.skills.length === 0}
      value={mainSkillValue(build.skills, build.main_socket_group)}
      options={mainSkillOptions(build.skills)}
      onChange={(nextGroup) => {
        onSelect(Number(nextGroup));
      }}
    />
  );
}

export { MainSkillSelect };
