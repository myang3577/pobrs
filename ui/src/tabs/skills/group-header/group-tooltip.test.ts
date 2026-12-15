// Levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Null values mirror Rust.
/* oxlint-disable unicorn/no-null */

import type { GemState, InactiveGem } from "../../../backend/types/skills/group-states";
import type { GroupGemStates, SkillEffect } from "../../../backend/types/gems";
import { describe, expect, it } from "vitest";
import type { SkillGroupView } from "../../../backend/types";
import { VALID_BUILD_VIEW } from "../../../testing/fixtures/build-view";
import { addSkillGroup } from "../../../backend/mock-edits";
import { groupTooltipLines } from "./group-tooltip";
import { parseBuildView } from "../../../backend/validate/build-view";
import { plainGem } from "../../../testing/fixtures/gems";

function state(level: number, quality: number, inactive: InactiveGem | null): GemState {
  return { inactive, level, level_bonuses: [], quality, quality_bonuses: [] };
}

/** An effect of gem `gem` at level 20 and quality 0, with `changes`. */
function effect(name: string, gem: number | null, changes: Partial<SkillEffect> = {}): SkillEffect {
  return {
    base_level: 20,
    base_quality: 0,
    color: null,
    gem,
    level: 20,
    name,
    quality: 0,
    ...changes,
  };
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

/** The text of each line, `---` for a separator, and the corruption mark after the text. */
function texts(group: SkillGroupView, states: GroupGemStates): readonly string[] {
  return groupTooltipLines(group, states).map((line) => {
    if (line.kind === "separator") {
      return "---";
    }
    return [line.text, line.corruption].filter(Boolean).join(" ");
  });
}

describe("socket group tooltip", () => {
  it("lists the active skill with its supports and bonuses, then the inactive gems", () => {
    const fireball = effect("Fireball", 0, {
      base_quality: 20,
      color: "int",
      level: 21,
      quality: 20,
    });
    const states: GroupGemStates = {
      active_skills: [
        { effects: [fireball, effect("Added Fire Damage", 2, { quality: 3 })], minion: null },
      ],
      gems: [state(21, 20, null), state(20, 0, "cannot_apply"), state(20, 3, null)],
    };
    expect(texts(GROUP, states)).toStrictEqual([
      "Active Skill #1:",
      "Fireball 20+1/20",
      "Added Fire Damage 20/0+3",
      "---",
      "Inactive Gems:",
      "Melee Physical Damage Support 20/0 (Cannot apply to any of the active skills)",
    ]);
    expect(groupTooltipLines(GROUP, states)[1]?.color).toBe("int");
  });

  it("shows the supports of the item and the imbued support, which have no gem", () => {
    const states: GroupGemStates = {
      active_skills: [
        {
          effects: [
            effect("Fireball", 0),
            effect("Burning Damage", null, { color: "str" }),
            effect("Elemental Focus", null, { base_level: 1, level: 1 }),
            effect("Added Fire Damage", 2),
          ],
          minion: null,
        },
      ],
      gems: [state(20, 0, null), state(20, 0, "cannot_apply"), state(20, 0, null)],
    };
    expect(texts(GROUP, states)).toStrictEqual([
      "Active Skill #1:",
      "Fireball 20/0",
      "Burning Damage 20/0",
      "Elemental Focus 1/0",
      "Added Fire Damage 20/0",
      "---",
      "Inactive Gems:",
      "Melee Physical Damage Support 20/0 (Cannot apply to any of the active skills)",
    ]);
    expect(groupTooltipLines(GROUP, states)[2]?.color).toBe("str");
  });

  it("shows the skill of the main minion after the effects of its active skill", () => {
    const group = { ...GROUP, gems: [plainGem("Summon Stone Golem")] };
    const states: GroupGemStates = {
      active_skills: [
        {
          effects: [effect("Summon Stone Golem", 0)],
          minion: effect("Default Attack", null, { base_level: 1, level: 1 }),
        },
      ],
      gems: [state(20, 0, null)],
    };
    expect(texts(group, states)).toStrictEqual([
      "Active Skill #1:",
      "Summon Stone Golem 20/0",
      "---",
      "Active Skill #1's Main Minion Skill:",
      "Default Attack 1/0",
    ]);
  });

  it("shows a support under each active skill that it supports", () => {
    const group = { ...GROUP, gems: [...GROUP.gems, plainGem("Cleave")] };
    const states: GroupGemStates = {
      active_skills: [
        { effects: [effect("Fireball", 0), effect("Added Fire Damage", 2)], minion: null },
        { effects: [effect("Cleave", 3), effect("Melee Physical Damage", 1)], minion: null },
      ],
      gems: group.gems.map(() => state(20, 0, null)),
    };
    expect(texts(group, states)).toStrictEqual([
      "Active Skill #1:",
      "Fireball 20/0",
      "Added Fire Damage 20/0",
      "---",
      "Active Skill #2:",
      "Cleave 20/0",
      "Melee Physical Damage 20/0",
    ]);
  });

  it("shows the source and no reason in a group of the inactive weapon set", () => {
    const group = { ...GROUP, granted_by: { name: "Crown of Eyes" } };
    const gems = GROUP.gems.map(() => state(20, 0, "weapon_set"));
    expect(texts(group, { active_skills: [], gems })).toStrictEqual([
      "Note: this group is disabled because it is socketed in the inactive weapon set.",
      "Source: Crown of Eyes",
      "---",
      "Inactive Gems:",
      "Fireball 20/20",
      "Melee Physical Damage Support 20/0",
      "Added Fire Damage Support 20/0",
    ]);
  });

  it("gives the upstream reason of a disabled or superseded gem", () => {
    const gems = [state(20, 20, "disabled"), state(20, 0, "superseded"), state(20, 0, null)];
    expect(texts(GROUP, { active_skills: [], gems })).toStrictEqual([
      "Inactive Gems:",
      "Fireball 20/20 (Disabled)",
      "Melee Physical Damage Support 20/0 (Superseded)",
      "Added Fire Damage Support 20/0",
    ]);
  });

  it("marks the corruption of a PoE 2 gem after the line of its effect", () => {
    const gems = [
      { ...plainGem("Fireball"), corruption: "level_up" as const },
      { ...plainGem("Added Fire Damage Support"), corruption: "corrupted" as const },
      { ...plainGem("Cleave"), corruption: "none" as const },
    ];
    const states: GroupGemStates = {
      active_skills: [
        {
          effects: [effect("Fireball", 0, { level: 21 }), effect("Added Fire Damage", 1)],
          minion: null,
        },
        { effects: [effect("Cleave", 2)], minion: null },
      ],
      gems: gems.map(() => state(20, 0, null)),
    };
    expect(texts({ ...GROUP, gems }, states)).toStrictEqual([
      "Active Skill #1:",
      "Fireball 20+1/0 C+1",
      "Added Fire Damage 20/0 C",
      "---",
      "Active Skill #2:",
      "Cleave 20/0",
    ]);
  });

  it("shows only explode source lines when explode_sources is present", () => {
    const group = { ...GROUP, granted_by: { name: "Enemy explosions" }, source: "Explode" };
    const states: GroupGemStates = {
      active_skills: [{ effects: [effect("Fireball", 0)], minion: null }],
      explode_sources: ["Profane Bloom", "Inpulsa's Broken Heart"],
      gems: [state(20, 0, null)],
    };
    expect(texts(group, states)).toStrictEqual([
      "Source: Profane Bloom",
      "Source: Inpulsa's Broken Heart",
    ]);
  });

  it("shows Custom Modifiers source when group.source is Config without granted_by", () => {
    const group = { ...GROUP, gems: [plainGem("Fireball")], granted_by: null, source: "Config" };
    const states: GroupGemStates = {
      active_skills: [{ effects: [effect("Fireball", 0)], minion: null }],
      gems: [state(20, 0, null)],
    };
    expect(texts(group, states)).toStrictEqual([
      "Source: Custom Modifiers",
      "---",
      "Active Skill #1:",
      "Fireball 20/0",
    ]);
  });
});
