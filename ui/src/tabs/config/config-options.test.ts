// @vitest-environment jsdom

// Counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  CONFIG_OPTIONS,
  POE2_QUEST_CHOICES,
  POE2_QUEST_OPTIONS,
  PRIDE_EFFECT,
  dedicatedInputsFor,
  matchesConfigQuery,
  optionsFor,
} from "./config-options";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { ConfigOptionField } from "./ConfigOptionField";
import type { ConfigValue } from "../../backend/types";
import { createElement } from "react";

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

/** `QUEST_CHOICE_KEYS` of `pob-poe2`, in order. */
const QUEST_CHOICE_KEYS = [
  "questAct 2Valley of the TitansMedallion",
  "questAct 3Venom CryptsVenom Draught",
  "questAct 4Eye of HinekoraTribal Medicine",
  "questAct 4Halls Of The DeadTawhoa's Test",
  "questAct 4Halls Of The DeadTasalio's Test",
  "questAct 4Halls Of The DeadNgamahu's Test",
  "questAct 4Abandoned PrisonGoddess of Justice",
  "questInterlude 2QimahSeven Pillars",
];

/** Exact `Options` texts of upstream `QuestRewards.lua`, one of each quest. */
const UPSTREAM_SAMPLES = [
  "30% increased Charm Effect Duration\n\t+1 Charm Slot",
  "30% increased Elemental Ailment Threshold",
  "+15% of Armour also applies to Elemental Damage\n\tGain Deflection Rating equal to 12% of Evasion Rating\n\t12% faster start of Energy Shield Recharge",
  "+5% to Lightning Resistance",
  "+5 to Intelligence",
  "+5% to Fire Resistance",
  "30% increased Mana Recovery from Flasks",
  "20% increased Presence Area Of Effect",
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

  it("lists the eight PoE 2 quests with a choice under the engine keys", () => {
    expect(POE2_QUEST_CHOICES.map((quest) => quest.name)).toStrictEqual(QUEST_CHOICE_KEYS);
    const poe2Dedicated = dedicatedInputsFor("poe2");
    expect(QUEST_CHOICE_KEYS.every((key) => poe2Dedicated.has(key))).toBe(true);
    expect(QUEST_CHOICE_KEYS.some((key) => dedicatedInputsFor("poe1").has(key))).toBe(false);
  });

  it("keeps the exact upstream reward texts of each quest choice", () => {
    expect(POE2_QUEST_CHOICES.map((quest) => quest.choices.length)).toStrictEqual([
      2, 3, 2, 2, 2, 2, 2, 7,
    ]);
    expect(
      POE2_QUEST_CHOICES.map((quest) =>
        quest.choices.find((choice) => UPSTREAM_SAMPLES.includes(choice)),
      ),
    ).toStrictEqual(UPSTREAM_SAMPLES);
    const lines = POE2_QUEST_CHOICES.flatMap((quest) =>
      quest.choices.flatMap((choice) => choice.split("\n\t")),
    );
    expect(lines.map((line) => line.trim())).toStrictEqual(lines);
    expect(lines).not.toContain("");
    expect(lines.slice(-7)).toStrictEqual([
      "5% increased Experience Gain",
      "-5% to all Elemental Resistances",
      "3% reduced Movement Speed",
      "15% reduced Global Armour, Evasion and Energy Shield",
      "20% reduced Presence Area Of Effect",
      "12% reduced Cooldown Recovery Rate",
      "5% reduced Attributes",
    ]);
  });

  it("matches search queries case-insensitively against any text", () => {
    expect(matchesConfigQuery("", "Rage")).toBe(true);
    expect(matchesConfigQuery("  rAgE ", "Rage")).toBe(true);
    expect(matchesConfigQuery("frenzy", "Rage", "multiplierRage")).toBe(false);
    expect(matchesConfigQuery("multiplier", "Rage", "multiplierRage")).toBe(true);
  });
});

/** Engine-verified combat conditions and enemy overrides of both games. */
const SHARED_COMBAT_KEYS = [
  "conditionEnemyCursed",
  "conditionEnemyIntimidated",
  "conditionEnemyUnnerved",
  "conditionEnemyMaimed",
  "conditionEnemyBlinded",
  "conditionKilledRecently",
  "conditionCritRecently",
  "conditionHitRecently",
  "conditionBeenHitRecently",
  "conditionStationary",
  "conditionMoving",
  "enemyFireResist",
  "enemyColdResist",
  "enemyLightningResist",
  "enemyChaosResist",
  "enemyArmour",
  "enemyEvasion",
];

const POE2_COMBAT_KEYS = [
  "conditionEnemyElectrocuted",
  "conditionUsingCharm",
  "conditionInfusionConsumedRecently",
  "conditionEnemyFireExposure",
  "conditionEnemyColdExposure",
  "conditionEnemyLightningExposure",
];

function namesOf(game: "poe1" | "poe2"): ReadonlySet<string> {
  return new Set(optionsFor(game).map((option) => option.name));
}

describe("engine-verified combat conditions", () => {
  it("offers the shared combat conditions and enemy overrides in both games", () => {
    expect(SHARED_COMBAT_KEYS.filter((key) => !namesOf("poe1").has(key))).toStrictEqual([]);
    expect(SHARED_COMBAT_KEYS.filter((key) => !namesOf("poe2").has(key))).toStrictEqual([]);
  });

  it("scopes Pride effect to PoE 1 and the charm, infusion, and exposure keys to PoE 2", () => {
    expect(namesOf("poe1").has("prideEffect")).toBe(true);
    expect(POE2_COMBAT_KEYS.filter((key) => !namesOf("poe2").has(key))).toStrictEqual([]);
    expect(POE2_COMBAT_KEYS.filter((key) => namesOf("poe1").has(key))).toStrictEqual([]);
  });

  it("does not offer the keys that the engine does not read", () => {
    expect(
      ["infusedChannellingInfusion", "arcLightningInfused", "prideEffect"].filter((key) =>
        namesOf("poe2").has(key),
      ),
    ).toStrictEqual([]);
  });

  it("allows negative enemy resistances and only non-negative armour", () => {
    const byName = new Map(CONFIG_OPTIONS.map((option) => [option.name, option]));
    expect(byName.get("enemyFireResist")?.min).toBeUndefined();
    expect(byName.get("enemyArmour")?.min).toBe(0);
  });

  it("sets Pride effect as text and shows the initial effect by default", () => {
    const onChange = vi.fn<(name: string, value: ConfigValue) => Promise<boolean>>();
    const onRemove = vi.fn<(name: string) => Promise<boolean>>();
    const option = PRIDE_EFFECT;
    render(createElement(ConfigOptionField, { onChange, onRemove, option, value: undefined }));
    const select = screen.getByLabelText("Pride effect");
    expect(select).toHaveProperty("value", "MIN");
    fireEvent.change(select, { target: { value: "MAX" } });
    expect(onChange).toHaveBeenCalledExactlyOnceWith("prideEffect", { type: "text", value: "MAX" });
  });
});
