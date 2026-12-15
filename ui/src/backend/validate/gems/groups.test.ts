// Null values mirror Rust Option<T> payloads.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import { describe, expect, it } from "vitest";
import { parseSkillGroupView } from "./groups";
import { plainGem } from "../../../testing/fixtures/gems";

const GROUP = {
  active_skill_gems: [],
  active_skill_part_counts: [],
  active_skills: [],
  display_label: "<No active skills>",
  enabled: true,
  gems: [],
  granted_by: null,
  group_count: null,
  imbued_support: null,
  include_in_full_dps: false,
  label: null,
  main_active_skill: 1,
  main_active_skill_calcs: 1,
  optimise_sockets: "hidden",
  slot: null,
  source: null,
  spirit_reservation_active: null,
  spirit_reserved_flat: null,
  spirit_reserved_percent: null,
  weapon_sets: null,
};

function parse(fields: Readonly<Record<string, unknown>>): ReturnType<typeof parseSkillGroupView> {
  return parseSkillGroupView({ ...GROUP, ...fields }, "get_build_view", 0);
}

function parseGem(
  fields: Readonly<Record<string, unknown>>,
): ReturnType<typeof parseSkillGroupView>["gems"][number] | undefined {
  return parse({ gems: [{ ...plainGem("Tornado Shot"), ...fields }] }).gems[0];
}

describe("skill group validator", () => {
  it("reads the skill part fields of a gem and rejects bad ones", () => {
    expect(parseGem({ part_count: 3, skill_part: 2 })).toMatchObject({
      part_count: 3,
      skill_part: 2,
    });
    expect(parseGem({ skill_part: null })?.skill_part).toBeNull();
    expect(() => parseGem({ part_count: "3" })).toThrow("part_count");
    expect(() => parseGem({ skill_part: "2" })).toThrow("skill_part");
  });

  it("reads the Vaal skills and the corruption of a gem and rejects bad ones", () => {
    const vaal_skills = [{ enabled: false, name: "Vaal Grace" }];
    expect(parseGem({ corruption: "level_up", vaal_skills })).toMatchObject({
      corruption: "level_up",
      vaal_skills,
    });
    expect(() => parseGem({ corruption: "yes" })).toThrow("corruption");
    expect(() => parseGem({ vaal_skills: [{ name: "Vaal Grace" }] })).toThrow("enabled");
  });

  it("reads what grants the group and requires display_label", () => {
    const granted_by = { name: "Doom Crown" };
    const parsed = parse({ granted_by });
    expect(parsed.granted_by).toStrictEqual(granted_by);
    expect("is_persistent_buff" in parsed).toBe(false);
    expect(() => parse({ granted_by: {} })).toThrow("name");
    expect(() => parse({ display_label: undefined })).toThrow("display_label");
  });
});
