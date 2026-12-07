// Stat fixture values read clearer as numeric literals.

// Props, DOM nodes, and test helpers use standard Testing Library types.

import type { BuildView, Game, StatMap } from "../backend/types";
import { describe, expect, it } from "vitest";
import { render, screen } from "@testing-library/react";
import { Sidebar } from "./Sidebar";
import { createElement } from "react";
import { demoBuild } from "../backend/mock-demo";
import { skillSpeedLabel } from "./sidebar-sections";

function renderWithStats(stats: StatMap, game: Game = "poe1"): HTMLElement {
  const build: BuildView = { ...demoBuild(game, true), non_finite_stats: {}, stats };
  render(createElement(Sidebar, { build, game }));
  return screen.getByRole("complementary", { name: "Build stats" });
}

function statRow(sidebar: HTMLElement, statKey: string): HTMLElement | undefined {
  return sidebar.querySelector<HTMLElement>(`.stat-row[data-stat="${statKey}"]`) ?? undefined;
}

function statLabel(sidebar: HTMLElement, statKey: string): HTMLElement | undefined {
  return statRow(sidebar, statKey)?.querySelector("dt") ?? undefined;
}

function statValue(sidebar: HTMLElement, statKey: string): HTMLElement | undefined {
  return statRow(sidebar, statKey)?.querySelector("dd") ?? undefined;
}

describe("sidebar max hit rows", () => {
  it("renders 5 individual colored max hit rows with compact values and exact tooltips", () => {
    const sidebar = renderWithStats({
      ChaosMaximumHitTaken: 8500,
      ColdMaximumHitTaken: 45_200,
      FireMaximumHitTaken: 1_250_000,
      LightningMaximumHitTaken: 32_100,
      PhysicalMaximumHitTaken: 12_400,
    });

    expect(statRow(sidebar, "PhysicalMaximumHitTaken")?.dataset["tone"]).toBe("phys");
    expect(statRow(sidebar, "FireMaximumHitTaken")?.dataset["tone"]).toBe("fire");
    expect(statRow(sidebar, "ColdMaximumHitTaken")?.dataset["tone"]).toBe("cold");
    expect(statValue(sidebar, "FireMaximumHitTaken")?.textContent).toBe("1.3M");
    expect(statValue(sidebar, "FireMaximumHitTaken")?.getAttribute("title")).toBe("1,250,000");
  });

  it("hides max hit rows whose value is zero or missing", () => {
    const sidebar = renderWithStats({
      ChaosMaximumHitTaken: 0,
      FireMaximumHitTaken: 15_000,
      PhysicalMaximumHitTaken: 0,
    });

    expect(statRow(sidebar, "PhysicalMaximumHitTaken")).toBeUndefined();
    expect(statRow(sidebar, "ChaosMaximumHitTaken")).toBeUndefined();
    expect(statRow(sidebar, "FireMaximumHitTaken")?.querySelector("dt")?.textContent).toBe(
      "Fire Max Hit",
    );
  });
});

describe(skillSpeedLabel, () => {
  it("selects Trigger, Cast, Attack, or fallback Speed labels without mislabeling spells", () => {
    expect([
      skillSpeedLabel({ CastRate: 4.5, Speed: 7.5, TriggerTime: 0.132 }),
      skillSpeedLabel({ SkillTriggerRate: 4, Speed: 4 }),
      skillSpeedLabel({ Accuracy: 900, AccuracyHitChance: 100, CastRate: 2.5, Speed: 2.5 }),
      skillSpeedLabel({ Accuracy: 900, AccuracyHitChance: 100, CastRate: 0, Speed: 0 }),
      skillSpeedLabel({ Accuracy: 900, AccuracyHitChance: 95, Speed: 6 }),
      skillSpeedLabel({ Speed: 0 }),
    ]).toStrictEqual([
      "Trigger Rate",
      "Trigger Rate",
      "Cast Rate",
      "Cast Rate",
      "Attack Rate",
      "Speed",
    ]);
  });

  it("hides the speed row when Speed is zero", () => {
    const sidebar = renderWithStats({
      Accuracy: 900,
      AccuracyHitChance: 100,
      CastRate: 0,
      Speed: 0,
    });
    expect(statRow(sidebar, "Speed")).toBeUndefined();
  });
});

describe("sidebar effective block, suppression, and raw dodge overcap", () => {
  it("prefers effective block/suppression, keeps dodge raw, and appends positive overcap", () => {
    const sidebar = renderWithStats({
      AttackDodgeChance: 30,
      AttackDodgeChanceOverCap: 5,
      BlockChance: 75,
      BlockChanceOverCap: 10,
      EffectiveAttackDodgeChance: 15,
      EffectiveBlockChance: 87.5,
      EffectiveSpellBlockChance: 75,
      EffectiveSpellDodgeChance: 12,
      EffectiveSpellSuppressionChance: 100,
      SpellBlockChance: 75,
      SpellBlockChanceOverCap: 5,
      SpellDodgeChance: 25,
      SpellDodgeChanceOverCap: 4,
      SpellSuppressionChance: 100,
      SpellSuppressionChanceOverCap: 14,
    });

    expect(statValue(sidebar, "BlockChance")?.textContent).toBe("87.5% (+10%)");
    expect(statValue(sidebar, "SpellBlockChance")?.textContent).toBe("75% (+5%)");
    expect(statValue(sidebar, "SpellSuppressionChance")?.textContent).toBe("100% (+14%)");
    expect(statValue(sidebar, "AttackDodgeChance")?.textContent).toBe("30% (+5%)");
    expect(statValue(sidebar, "SpellDodgeChance")?.textContent).toBe("25% (+4%)");
  });

  it("falls back to raw block chance when effective keys are absent", () => {
    const sidebar = renderWithStats({ BlockChance: 45, SpellBlockChance: 20 });

    expect(statValue(sidebar, "BlockChance")?.textContent).toBe("45%");
    expect(statValue(sidebar, "SpellBlockChance")?.textContent).toBe("20%");
  });
});

describe("sidebar recovery, leech, costs, DoT, and burst rows", () => {
  it("prefers regen recovery keys and shows non-zero leech, multi-hit burst, and cost rows", () => {
    const sidebar = renderWithStats({
      AverageBurstDamage: 65_400,
      AverageBurstHits: 3,
      ESCost: 0,
      LifeCost: 14,
      LifeLeechGainRate: 840.2,
      LifeRegen: 50,
      LifeRegenRecovery: 120.4,
      ManaCost: 32,
      TotalDot: 185_200,
    });

    expect([
      statValue(sidebar, "LifeRegen")?.textContent,
      statValue(sidebar, "LifeLeechGainRate")?.textContent,
      statValue(sidebar, "ManaCost")?.textContent,
      statRow(sidebar, "ESCost"),
      statValue(sidebar, "AverageBurstDamage")?.textContent,
      statValue(sidebar, "TotalDot")?.textContent,
    ]).toStrictEqual(["120.4", "840.2", "32", undefined, "65.4K", "185.2K"]);
  });

  it("hides single-hit burst and duplicate DoT rows, showing totals only when distinct or capped", () => {
    const single = renderWithStats({
      AverageBurstDamage: 500,
      AverageBurstHits: 1,
      AverageDamage: 500,
      FullDotDPS: 5000,
      PoisonDPS: 5000,
      TotalDotDPS: 5000,
      TotalPoisonDPS: 5000,
    });

    expect(statRow(single, "AverageBurstDamage")).toBeUndefined();
    expect(statValue(single, "PoisonDPS")?.textContent).toBe("5,000.0");
    expect(statRow(single, "TotalPoisonDPS")).toBeUndefined();
    expect(statRow(single, "TotalDotDPS")).toBeUndefined();
    expect(statRow(single, "FullDotDPS")).toBeUndefined();
  });

  it.each([
    "BurningGroundDPS",
    "CausticGroundDPS",
    "MirageBurningGroundDPS",
    "MirageCausticGroundDPS",
    "TotalIgniteDPS",
  ])("hides TotalDotDPS when it equals single DoT stat %s", (statKey) => {
    const singleDotDps = 4000;
    const sidebar = renderWithStats(
      Object.fromEntries([
        [statKey, singleDotDps],
        ["TotalDotDPS", singleDotDps],
      ]),
    );
    expect(statRow(sidebar, "TotalDotDPS")).toBeUndefined();
  });

  it("shows stacked poison, combined multi-DoT, and capped FullDotDPS when distinct", () => {
    const multi = renderWithStats({
      BleedDPS: 2000,
      FullDotDPS: 35_791_394,
      IgniteDPS: 3000,
      PoisonDPS: 1000,
      TotalDotDPS: 15_000,
      TotalPoisonDPS: 10_000,
    });

    expect(statValue(multi, "PoisonDPS")?.textContent).toBe("1,000.0");
    expect(statValue(multi, "TotalPoisonDPS")?.textContent).toBe("10.0K");
    expect(statValue(multi, "TotalDotDPS")?.textContent).toBe("15.0K");
    expect(statValue(multi, "FullDotDPS")?.textContent).toBe("35.8M");
  });

  it("applies pool tones to labels and keeps values neutral or red when negative", () => {
    const sidebar = renderWithStats({
      ChaosResist: -60,
      EnergyShield: 2400,
      Life: 5100,
      Mana: 600,
      ManaUnreserved: -25,
      NetLifeRegen: -42.5,
      Ward: 1200,
    });

    expect([
      statLabel(sidebar, "Life")?.dataset["tone"],
      statLabel(sidebar, "Ward")?.dataset["tone"],
      statValue(sidebar, "Life")?.dataset["tone"],
      statValue(sidebar, "Ward")?.dataset["tone"],
    ]).toStrictEqual(["life", "ward", undefined, undefined]);
    expect([
      statValue(sidebar, "ChaosResist")?.dataset["negative"],
      statValue(sidebar, "NetLifeRegen")?.dataset["negative"],
      statValue(sidebar, "Mana")?.dataset["negative"],
    ]).toStrictEqual(["true", "true", "true"]);
  });
});
