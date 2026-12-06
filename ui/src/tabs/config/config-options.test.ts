// Counts read clearer as literals.

import {
  CONFIG_OPTIONS,
  POE2_QUEST_OPTIONS,
  dedicatedInputsFor,
  optionsFor,
} from "./config-options";
import { describe, expect, it } from "vitest";

const EXPECTED_POE2_QUEST_KEYS = [
  "questAct 1ClearfellBeira",
  "questAct 1FreythornKing In The Mists",
  "questAct 1Ogham ManorCandlemass",
  "questAct 2Spires of DesharSisters of Garukhan Shrine",
  "questAct 3Azak BogIgnagduk",
  "questAct 3Jiquani's MachinariumBlackjaw",
  "questAct 4Eye of HinekoraSilent Hall",
  "questInterlude 2Khari CrossingMolten Shrine",
  "questInterlude 3Kriar VillageLythara",
];

describe("config options catalog", () => {
  it("has unique option names and skips unconsumed engine keys", () => {
    const names = CONFIG_OPTIONS.map((option) => option.name);
    expect(new Set(names).size).toBe(names.length);
    expect(names).not.toContain("multiplierCombo");
    expect(names).not.toContain("multiplierImpalesOnEnemy");
  });

  it("scopes game-specific options to PoE 1 and PoE 2", () => {
    const poe1Names = new Set(optionsFor("poe1").map((option) => option.name));
    const poe2Names = new Set(optionsFor("poe2").map((option) => option.name));

    expect([
      poe1Names.has("useBrineCharges"),
      poe2Names.has("useBrineCharges"),
      poe1Names.has("buffFortification"),
      poe1Names.has("overrideFortification"),
      poe2Names.has("buffFortification"),
    ]).toStrictEqual([true, false, true, true, false]);

    expect([
      poe2Names.has("buffLifetap"),
      poe2Names.has("conditionOnConsecratedGround"),
      poe2Names.has("conditionEnemyArmourBroken"),
      poe2Names.has("multiplierTailwind"),
      poe1Names.has("buffTailwind"),
      poe2Names.has("buffTailwind"),
      poe2Names.has("buffConsecratedGround"),
      poe2Names.has("useRage"),
      poe1Names.has("buffLifetap"),
      poe1Names.has("conditionEnemyArmourBroken"),
    ]).toStrictEqual([true, true, true, true, true, false, false, false, false, false]);
  });

  it("allows signed integer values for resistancePenalty", () => {
    const penalty = CONFIG_OPTIONS.find((option) => option.name === "resistancePenalty");
    expect(penalty).toMatchObject({ games: ["poe1", "poe2"], integer: true, kind: "number" });
    expect(penalty?.min).toBeUndefined();
  });

  it("lists all nine default-on PoE 2 campaign quest keys", () => {
    expect(POE2_QUEST_OPTIONS.map((quest) => quest.name)).toStrictEqual(EXPECTED_POE2_QUEST_KEYS);
    const poe2Dedicated = dedicatedInputsFor("poe2");
    const poe1Dedicated = dedicatedInputsFor("poe1");
    expect(EXPECTED_POE2_QUEST_KEYS.every((key) => poe2Dedicated.has(key))).toBe(true);
    expect(EXPECTED_POE2_QUEST_KEYS.some((key) => poe1Dedicated.has(key))).toBe(false);
    expect([poe1Dedicated.has("bandit"), poe2Dedicated.has("bandit")]).toStrictEqual([true, false]);
  });
});
