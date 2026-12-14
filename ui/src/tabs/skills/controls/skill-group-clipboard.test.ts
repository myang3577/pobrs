// Levels, qualities, and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Fixtures mirror the JSON that the Rust commands return, including null.
/* oxlint-disable unicorn/no-null */

import type { GemView, SkillGroupView } from "../../../backend/types";
import { describe, expect, it } from "vitest";
import { formatSkillGroup, parseSkillGroupText } from "./skill-group-clipboard";

const FIREBALL: GemView = {
  corruption: null,
  count: 1,
  enabled: true,
  is_granted: false,
  is_support: false,
  level: 20,
  name_spec: "Fireball",
  part_count: 0,
  quality: 20,
  skill_mine_count: null,
  skill_part: null,
  skill_stage_count: null,
  vaal_skills: [],
};

const GROUP: SkillGroupView = {
  active_skill_gems: [0],
  active_skill_part_counts: [0],
  active_skills: ["Fireball"],
  display_label: "Main",
  enabled: true,
  gems: [
    FIREBALL,
    {
      corruption: null,
      count: 2,
      enabled: false,
      is_granted: false,
      is_support: true,
      level: 18,
      name_spec: "Added Fire Damage",
      part_count: 0,
      quality: 0,
      skill_mine_count: null,
      skill_part: null,
      skill_stage_count: null,
      vaal_skills: [],
    },
  ],
  granted_by: null,
  group_count: null,
  imbued_support: null,
  include_in_full_dps: false,
  is_persistent_buff: false,
  label: "Main",
  main_active_skill: 1,
  main_active_skill_calcs: 1,
  optimise_sockets: "hidden",
  slot: "Body Armour",
  source: null,
  spirit_reservation_active: null,
  spirit_reserved_flat: null,
  spirit_reserved_percent: null,
  weapon_sets: null,
};

describe("skill group clipboard text", () => {
  it("writes the upstream CopySocketGroup text", () => {
    expect(formatSkillGroup(GROUP)).toBe(
      "Label: Main\r\nSlot: Body Armour\r\nFireball 20/20  1\r\nAdded Fire Damage 18/0 DISABLED 2\r\n",
    );
  });

  it("reads the copied text back with label, slot, state, and count", () => {
    const paste = parseSkillGroupText(formatSkillGroup(GROUP));
    expect(paste?.label).toBe("Main");
    expect(paste?.slot).toBe("Body Armour");
    expect(paste?.gems).toStrictEqual([
      {
        corruption: "none",
        count: 1,
        enabled: true,
        level: 20,
        name_spec: "Fireball",
        quality: 20,
      },
      {
        corruption: "none",
        count: 2,
        enabled: false,
        level: 18,
        name_spec: "Added Fire Damage",
        quality: 0,
      },
    ]);
  });

  it("copies and reads the corruption of a PoE 2 gem like upstream", () => {
    const corruptions = [
      ["level_up", "Fireball 20/20  1 C+1\r\n"],
      ["level_down", "Fireball 20/20  1 C-1\r\n"],
      ["corrupted", "Fireball 20/20  1 C\r\n"],
      ["none", "Fireball 20/20  1\r\n"],
    ] as const;
    for (const [corruption, line] of corruptions) {
      const gems = [{ ...FIREBALL, corruption }];
      const text = formatSkillGroup({ ...GROUP, gems });
      expect(text).toContain(line);
      expect(parseSkillGroupText(text)?.gems[0]?.corruption).toBe(corruption);
      expect(parseSkillGroupText(JSON.stringify({ gems }))?.gems[0]?.corruption).toBe(corruption);
    }
  });

  it("copies and reads the weapon sets of a PoE 2 group", () => {
    const allSets = { set1: true, set2: true, set3: true } as const;
    const cases = [
      [2, allSets, "Both"],
      [3, allSets, "All"],
      [2, { set1: true, set2: false, set3: false }, "Set 1"],
      [2, { set1: false, set2: true, set3: false }, "Set 2"],
      [3, { set1: false, set2: false, set3: true }, "Set 3"],
      [3, { set1: true, set2: false, set3: true }, "Sets 1, 3"],
    ] as const;
    for (const [count, sets, label] of cases) {
      const weaponSets = { count, fixed: null, sets, valid: [true, true, true] as const };
      const text = formatSkillGroup({ ...GROUP, weapon_sets: weaponSets });
      expect(text).toContain(`Weapon Set: ${label}\r\n`);
      expect(parseSkillGroupText(text)?.weapon_sets).toStrictEqual(sets);
    }
    expect(parseSkillGroupText("Arc 19/0  1\n")?.weapon_sets).toStrictEqual(allSets);
  });

  it("reads a SkillGroupPaste JSON object", () => {
    const json = JSON.stringify({
      enabled: false,
      gems: [{ gem_id: "Gems/Arc", level: 5, name_spec: "Arc", quality: 10 }],
      include_in_full_dps: true,
      label: "Clear",
    });
    expect(parseSkillGroupText(json)).toStrictEqual({
      enabled: false,
      gems: [
        {
          corruption: "none",
          count: 1,
          enabled: true,
          gem_id: "Gems/Arc",
          level: 5,
          name_spec: "Arc",
          quality: 10,
          skill_id: null,
        },
      ],
      include_in_full_dps: true,
      label: "Clear",
      slot: null,
      weapon_sets: { set1: true, set2: true, set3: true },
    });
  });

  it("rejects arbitrary non-skill text, item text, URLs, and empty payloads", () => {
    const rejected = [
      "  \n ",
      '{"gems": []}',
      "{}",
      "Weapon Set: Set 1",
      "https://pobb.in/example",
      "Rarity: RARE\nTitan Cord\nLeather Belt\n+60 to maximum Life",
      "Label: Aura\nVitality\nDetermination",
    ];
    expect(rejected.filter((text) => parseSkillGroupText(text) !== undefined)).toStrictEqual([]);
  });

  it("normalizes fractional, negative, and malformed numeric fields for Rust u32 IPC", () => {
    const floatText = parseSkillGroupText("Arc 20/0  2.9\nSpark 0/15  0.4\n");
    expect(floatText?.gems).toStrictEqual([
      { corruption: "none", count: 2, enabled: true, level: 20, name_spec: "Arc", quality: 0 },
      { corruption: "none", count: 1, enabled: true, level: 1, name_spec: "Spark", quality: 15 },
    ]);
    expect(parseSkillGroupText("Arc 20/0  .\nSpark 20/0  1.2.3\n")).toBeUndefined();

    const json = JSON.stringify({
      gems: [
        { count: 2.7, level: 19.8, name_spec: "Arc", quality: 14.9 },
        { count: -5, level: -2, name_spec: "Spark", quality: -1 },
      ],
    });
    expect(parseSkillGroupText(json)?.gems).toStrictEqual([
      {
        corruption: "none",
        count: 2,
        enabled: true,
        gem_id: null,
        level: 19,
        name_spec: "Arc",
        quality: 14,
        skill_id: null,
      },
      {
        corruption: "none",
        count: 1,
        enabled: true,
        gem_id: null,
        level: 1,
        name_spec: "Spark",
        quality: 0,
        skill_id: null,
      },
    ]);
  });
});
