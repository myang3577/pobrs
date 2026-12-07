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
  it("selects Trigger, Cast, Attack, Hit, or fallback Speed labels from stats", () => {
    expect(skillSpeedLabel({ CastRate: 4.5, Speed: 7.5, TriggerTime: 0.132 })).toBe("Trigger Rate");
    expect(skillSpeedLabel({ CastRate: 3.4, Speed: 3.4 })).toBe("Cast Rate");
    expect(skillSpeedLabel({ AccuracyHitChance: 100, Speed: 6 })).toBe("Attack Rate");
    expect(skillSpeedLabel({ HitSpeed: 4, Speed: 2 })).toBe("Hit Rate");
    expect(skillSpeedLabel({ Speed: 2 })).toBe("Speed");
  });
});

describe("sidebar effective block and suppression overcap", () => {
  it("prefers effective chances and appends positive overcap percentages", () => {
    const sidebar = renderWithStats({
      BlockChance: 75,
      BlockChanceOverCap: 10,
      EffectiveBlockChance: 87.5,
      EffectiveSpellBlockChance: 75,
      EffectiveSpellSuppressionChance: 100,
      SpellBlockChance: 75,
      SpellBlockChanceOverCap: 5,
      SpellSuppressionChance: 100,
      SpellSuppressionChanceOverCap: 14,
    });

    expect(statValue(sidebar, "BlockChance")?.textContent).toBe("87.5% (+10%)");
    expect(statValue(sidebar, "SpellBlockChance")?.textContent).toBe("75% (+5%)");
    expect(statValue(sidebar, "SpellSuppressionChance")?.textContent).toBe("100% (+14%)");
  });

  it("falls back to raw block chance when effective keys are absent", () => {
    const sidebar = renderWithStats({ BlockChance: 45, SpellBlockChance: 20 });

    expect(statValue(sidebar, "BlockChance")?.textContent).toBe("45%");
    expect(statValue(sidebar, "SpellBlockChance")?.textContent).toBe("20%");
  });
});

describe("sidebar recovery, leech, costs, DoT, and burst rows", () => {
  it("prefers regen recovery keys and shows non-zero leech, burst, and cost rows", () => {
    const sidebar = renderWithStats({
      AverageBurstDamage: 65_400,
      ESCost: 0,
      LifeCost: 14,
      LifeLeechGainRate: 840.2,
      LifeRegen: 50,
      LifeRegenRecovery: 120.4,
      ManaCost: 32,
      TotalDot: 185_200,
    });

    expect(statValue(sidebar, "LifeRegen")?.textContent).toBe("120.4");
    expect(statValue(sidebar, "LifeLeechGainRate")?.textContent).toBe("840.2");
    expect(statValue(sidebar, "ManaCost")?.textContent).toBe("32");
    expect(statRow(sidebar, "ESCost")).toBeUndefined();
    expect(statValue(sidebar, "AverageBurstDamage")?.textContent).toBe("65.4K");
  });

  it("marks pool tones and highlights negative net recovery and resistances in red", () => {
    const sidebar = renderWithStats({
      ChaosResist: -60,
      EnergyShield: 2400,
      Life: 5100,
      Mana: 600,
      ManaUnreserved: -25,
      NetLifeRegen: -42.5,
      Ward: 1200,
    });

    expect(statValue(sidebar, "Life")?.dataset["tone"]).toBe("life");
    expect(statValue(sidebar, "Ward")?.dataset["tone"]).toBe("ward");
    expect(statValue(sidebar, "ChaosResist")?.dataset["negative"]).toBe("true");
    expect(statValue(sidebar, "NetLifeRegen")?.dataset["negative"]).toBe("true");
    expect(statValue(sidebar, "Mana")?.dataset["negative"]).toBe("true");
  });
});
