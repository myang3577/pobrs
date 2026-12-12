// Levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Null values mirror Rust.
/* oxlint-disable unicorn/no-null */

import type { GemState, InactiveGem } from "../../../backend/types/gems";
import { describe, expect, it } from "vitest";
import type { SkillGroupView } from "../../../backend/types";
import { VALID_BUILD_VIEW } from "../../../testing/fixtures/build-view";
import { addSkillGroup } from "../../../backend/mock-edits";
import { groupTooltipLines } from "./group-tooltip";
import { parseBuildView } from "../../../backend/validate/build-view";
import { plainGem } from "../../../testing/fixtures/gems";

function state(level: number, quality: number, inactive: InactiveGem | null): GemState {
  return { inactive, level, level_bonuses: [], quality, quality_bonuses: [], supporting: [] };
}

/** A new empty group of the mock backend. */
function newGroup(): SkillGroupView {
  const [group] = addSkillGroup(parseBuildView(VALID_BUILD_VIEW, "test"), null, null).skills;
  if (group === undefined) {
    throw new Error("the mock backend added no group");
  }
  return group;
}

/** Fireball with two supports. The first support does nothing. */
const GROUP: SkillGroupView = {
  ...newGroup(),
  active_skill_gems: [0],
  active_skill_part_counts: [0],
  active_skills: ["Fireball"],
  gems: [
    { ...plainGem("Fireball"), color: "int", quality: 20 },
    { ...plainGem("Melee Physical Damage Support"), is_support: true },
    { ...plainGem("Added Fire Damage Support"), color: "int", is_support: true },
  ],
};

function texts(group: SkillGroupView, states: readonly GemState[]): readonly string[] {
  return groupTooltipLines(group, states).map((line) => line.text);
}

describe("socket group tooltip", () => {
  it("lists the active skill with its supports and bonuses, then the inactive gems", () => {
    const states = [
      state(21, 20, null),
      state(20, 0, "cannot_apply"),
      { ...state(20, 3, null), supporting: [0] },
    ];
    expect(texts(GROUP, states)).toStrictEqual([
      "Active Skill #1:",
      "Fireball 20+1/20",
      "Added Fire Damage Support 20/0+3",
      "Inactive Gems:",
      "Melee Physical Damage Support 20/0 (Cannot apply to any of the active skills)",
    ]);
    expect(groupTooltipLines(GROUP, states)[1]?.color).toBe("int");
  });

  it("shows a support under the active skill it supports", () => {
    const group = {
      ...GROUP,
      active_skill_gems: [0, 3],
      active_skill_part_counts: [0, 0],
      active_skills: ["Fireball", "Cleave"],
      gems: [...GROUP.gems, plainGem("Cleave")],
    };
    const states = [
      state(20, 0, null),
      { ...state(20, 0, null), supporting: [1] },
      { ...state(20, 0, null), supporting: [0] },
      state(20, 0, null),
    ];
    expect(texts(group, states)).toStrictEqual([
      "Active Skill #1:",
      "Fireball 20/20",
      "Added Fire Damage Support 20/0",
      "Active Skill #2:",
      "Cleave 20/0",
      "Melee Physical Damage Support 20/0",
    ]);
  });

  it("shows the source and no reason in a group of the inactive weapon set", () => {
    const group = { ...GROUP, granted_by: { name: "Crown of Eyes" } };
    const states = GROUP.gems.map(() => state(20, 0, "weapon_set"));
    expect(texts(group, states)).toStrictEqual([
      "Note: this group is disabled because it is socketed in the inactive weapon set.",
      "Source: Crown of Eyes",
      "Inactive Gems:",
      "Fireball 20/20",
      "Melee Physical Damage Support 20/0",
      "Added Fire Damage Support 20/0",
    ]);
  });

  it("gives the upstream reason of a disabled or superseded gem", () => {
    const states = [state(20, 20, "disabled"), state(20, 0, "superseded"), state(20, 0, null)];
    expect(texts({ ...GROUP, active_skill_gems: [], active_skills: [] }, states)).toStrictEqual([
      "Inactive Gems:",
      "Fireball 20/20 (Disabled)",
      "Melee Physical Damage Support 20/0 (Superseded)",
      "Added Fire Damage Support 20/0",
    ]);
  });
});
