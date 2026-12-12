// Gem names and positions read clearer as literals. Fixtures mirror the JSON with null.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { GemView, SkillGroupView } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import { groupPairs } from "./group-matching";

function gem(name: string, level = 20): GemView {
  return {
    color: "str",
    corruption: null,
    count: 1,
    enabled: true,
    is_granted: false,
    is_support: name.endsWith("Support"),
    level,
    name_spec: name,
    part_count: 0,
    quality: 0,
    skill_mine_count: null,
    skill_part: null,
    skill_stage_count: null,
    vaal_skills: [],
  };
}

function group(names: readonly string[], imbued: string | null = null): SkillGroupView {
  return {
    active_skill_gems: [],
    active_skill_part_counts: [],
    active_skills: [],
    enabled: true,
    gems: names.map((name) => gem(name)),
    granted_by: null,
    group_count: null,
    imbued_support: imbued,
    include_in_full_dps: false,
    is_persistent_buff: false,
    label: null,
    main_active_skill: 1,
    main_active_skill_calcs: 1,
    slot: null,
    source: null,
    spirit_reservation_active: null,
    spirit_reserved_flat: null,
    spirit_reserved_percent: null,
    weapon_sets: null,
  };
}

function shown(entries: ReturnType<typeof groupPairs>[number]["primaryGems"]): string[] {
  return entries.map((entry) => `${entry.status}:${entry.name}`);
}

describe("socket group matching of the compare skills view", () => {
  it("pairs the most similar groups first and lists the rest alone", () => {
    const primary = [group(["Cleave", "Ruthless"]), group(["Blood Rage"]), group(["Haste"])];
    const compared = [group(["Blood Rage"]), group(["Cleave", "Brutality"]), group(["Grace"])];
    const pairs = groupPairs(primary, compared);
    expect(pairs.map((pair) => [pair.primaryIndex, pair.comparedIndex])).toStrictEqual([
      [1, 0],
      [0, 1],
      [2, undefined],
      [undefined, 2],
    ]);
    const [, cleave, alone] = pairs.map((pair) => [
      shown(pair.primaryGems),
      shown(pair.comparedGems),
    ]);
    expect(cleave).toStrictEqual([
      ["common:Cleave", "additional:Ruthless", "missing:Brutality"],
      ["common:Cleave", "additional:Brutality", "missing:Ruthless"],
    ]);
    expect(alone).toStrictEqual([["additional:Haste"], []]);
  });

  it("counts the imbued support of a group as a gem", () => {
    const pairs = groupPairs([group(["Cleave"], "Fortify")], [group(["Cleave", "Fortify"])]);
    expect(pairs.map((pair) => shown(pair.primaryGems))).toStrictEqual([
      ["common:Cleave", "common:Fortify"],
    ]);
  });
});
