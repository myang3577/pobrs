// Parity tests for the deterministic mock build diff engine.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, unicorn/no-null */

import type { BuildView, GemView, SkillGroupView } from "../../types";
import { POE1_XML, evaluatedBuild } from "../../../testing/test-support";
import { describe, expect, it } from "vitest";
import { diffBuilds } from "./compare";

function firstOrThrow<Entry>(list: readonly Entry[], label: string): Entry {
  const [entry] = list;
  if (entry === undefined) {
    throw new Error(`expected demo build to have ${label}`);
  }
  return entry;
}

function gemFrom(template: GemView, patch: Partial<GemView>): GemView {
  return { ...template, ...patch };
}

function groupFrom(template: SkillGroupView, patch: Partial<SkillGroupView>): SkillGroupView {
  return { ...template, ...patch };
}

describe("mock diffBuilds parity", () => {
  it("emits character choices, customMods, and codepoint-sorted config keys", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const left: BuildView = {
      ...base,
      ascend_class_name: "Juggernaut",
      bandit: "None",
      class_name: "Marauder",
      config: [
        { kind: "text", name: "bandit", value: "  " },
        { kind: "bool", name: "ZebraFlag", value: "true" },
        { kind: "bool", name: "alphaFlag", value: "true" },
      ],
      custom_mod_blocks: [{ enabled: true, text: "+10 to Strength", title: "Default" }],
      pantheon_major: "None",
      pantheon_minor: null,
    };
    const right: BuildView = {
      ...left,
      ascend_class_name: "Chieftain",
      bandit: "Alira",
      class_name: "Duelist",
      config: [{ kind: "text", name: "pantheonMajorGod", value: "BrineKing" }],
      custom_mod_blocks: [
        { enabled: true, text: "+20 to Strength", title: "Buffs" },
        { enabled: false, text: "ignored", title: "Off" },
      ],
    };

    const diff = diffBuilds(left, right);
    expect(diff.config).toStrictEqual([
      { base_value: "Marauder", key: "className", kind: "changed", target_value: "Duelist" },
      {
        base_value: "Juggernaut",
        key: "ascendClassName",
        kind: "changed",
        target_value: "Chieftain",
      },
      { base_value: null, key: "bandit", kind: "added", target_value: "Alira" },
      { base_value: null, key: "pantheonMajorGod", kind: "added", target_value: "BrineKing" },
      { base_value: "true", key: "ZebraFlag", kind: "removed", target_value: null },
      { base_value: "true", key: "alphaFlag", kind: "removed", target_value: null },
      {
        base_value: "+10 to Strength",
        key: "customMods",
        kind: "changed",
        target_value: "+20 to Strength",
      },
    ]);
  });

  it("uses target-first trimmed group labels, one-to-one duplicate gems, and slot changes", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const groupTemplate = firstOrThrow(base.skills, "a skill group");
    const gemTemplate = firstOrThrow(groupTemplate.gems, "a gem");
    const left: BuildView = {
      ...base,
      skills: [
        groupFrom(groupTemplate, {
          gems: [
            gemFrom(gemTemplate, { level: 20, name_spec: "Spell Echo", quality: 0 }),
            gemFrom(gemTemplate, { level: 19, name_spec: "Spell Echo", quality: 0 }),
          ],
          label: "Old Name",
          slot: "Body Armour",
        }),
        groupFrom(groupTemplate, {
          gems: [gemFrom(gemTemplate, { name_spec: "Dash" })],
          label: "  ",
          slot: "Boots",
        }),
      ],
    };
    const right: BuildView = {
      ...left,
      skills: [
        groupFrom(groupTemplate, {
          gems: [
            gemFrom(gemTemplate, { level: 20, name_spec: "Spell Echo", quality: 0 }),
            gemFrom(gemTemplate, { level: 20, name_spec: "Spell Echo", quality: 20 }),
          ],
          label: "  Main Setup  ",
          slot: "Body Armour",
        }),
        groupFrom(groupTemplate, {
          gems: [gemFrom(gemTemplate, { name_spec: "Dash" })],
          label: "  ",
          slot: "Gloves",
        }),
      ],
    };

    const diff = diffBuilds(left, right);
    expect(diff.skills).toHaveLength(2);
    expect(diff.skills[0]?.label).toBe("Main Setup");
    expect(diff.skills[0]?.gem_diffs).toStrictEqual([
      {
        base_enabled: true,
        base_level: 19,
        base_quality: 0,
        kind: "changed",
        name: "Spell Echo",
        target_enabled: true,
        target_level: 20,
        target_quality: 20,
      },
    ]);
    expect(diff.skills[1]?.label).toBe("Dash");
    expect(diff.skills[1]?.gem_diffs).toStrictEqual([]);
  });

  it("parses item identity and raw_text_changed like Rust", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const magicRaw =
      "Item Class: Rings\nRarity: Magic\n--------\nSapphire Ring of the Bear\n+20% to Cold Resistance";
    const rareRaw = "Rarity: Rare\nDoom Bite\nSteel Ring\n+50 to maximum Life";
    const template = firstOrThrow(base.items, "an equipped item");
    const left: BuildView = {
      ...base,
      items: [{ ...template, active: true, id: 1, raw: magicRaw, slot: "Ring 1" }],
    };
    const right: BuildView = {
      ...base,
      items: [
        { ...template, active: false, id: 1, raw: magicRaw, slot: "Ring 1" },
        { ...template, active: true, id: 2, raw: rareRaw, slot: "Ring 2" },
      ],
    };

    const diff = diffBuilds(left, right);
    expect(diff.items).toStrictEqual([
      {
        base_active: true,
        base_summary: {
          base_name: "Sapphire Ring of the Bear",
          item_id: 1,
          name: "Sapphire Ring of the Bear",
          rarity: "MAGIC",
          raw_text_changed: false,
        },
        kind: "changed",
        slot: "Ring 1",
        target_active: false,
        target_summary: {
          base_name: "Sapphire Ring of the Bear",
          item_id: 1,
          name: "Sapphire Ring of the Bear",
          rarity: "MAGIC",
          raw_text_changed: false,
        },
      },
      {
        base_active: null,
        base_summary: null,
        kind: "added",
        slot: "Ring 2",
        target_active: true,
        target_summary: {
          base_name: "Steel Ring",
          item_id: 2,
          name: "Doom Bite",
          rarity: "RARE",
          raw_text_changed: true,
        },
      },
    ]);
  });

  it("guards non-finite stat ratios and normalizes negative zero", async () => {
    const base = await evaluatedBuild(POE1_XML);
    const left: BuildView = {
      ...base,
      stats: { Overflow: Number.MIN_VALUE, ZeroBase: -0 },
    };
    const right: BuildView = {
      ...base,
      stats: { Overflow: Number.MAX_VALUE, ZeroBase: 10 },
    };

    const diff = diffBuilds(left, right);
    expect(diff.stats).toStrictEqual([
      {
        base_value: Number.MIN_VALUE,
        delta: Number.MAX_VALUE,
        key: "Overflow",
        relative_delta: null,
        target_value: Number.MAX_VALUE,
      },
      {
        base_value: 0,
        delta: 10,
        key: "ZeroBase",
        relative_delta: null,
        target_value: 10,
      },
    ]);
    expect(Object.is(diff.stats[1]?.base_value, 0)).toBe(true);
  });
});
