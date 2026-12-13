// Test fixtures mirror BuildView payloads from Rust, including null for Option::None.
/* oxlint-disable unicorn/no-null */

import type { BuildView, Game, StatMap } from "../../backend/types";
import { describe, expect, it } from "vitest";
import type { PreviewStatGroup } from "./preview-types";
import type { SidebarRow } from "../../backend/types/calcs";
import { buildOffenceItems } from "./preview-offence";
import { buildPreviewStatGroups } from "./preview-stats";
import { demoBuild } from "../../backend/mock-demo";

function makeBuild(game: Game, overrides: Partial<BuildView> = {}): BuildView {
  return {
    ...demoBuild(game, true),
    ...overrides,
  };
}

function withStats(game: Game, stats: StatMap, overrides: Partial<BuildView> = {}): BuildView {
  return makeBuild(game, {
    ...overrides,
    non_finite_stats: overrides.non_finite_stats ?? {},
    sidebar: overrides.sidebar ?? { minion: [], player: [], skill_disabled: false, warnings: [] },
    stats,
  });
}

function playerSpeedRow(build: BuildView): SidebarRow {
  const row = build.sidebar.player
    .flatMap((section) => section.blocks.flat())
    .find((item) => item.key === "Speed");
  if (row === undefined) {
    throw new Error("expected the demo player Speed row");
  }
  return row;
}

function groupValues(
  groups: readonly PreviewStatGroup[],
  id: PreviewStatGroup["id"],
): Record<string, string> {
  const group = groups.find((entry) => entry.id === id);
  if (group === undefined) {
    return {};
  }
  return Object.fromEntries(
    group.items.map((item) => [item.key, item.parts.map((part) => part.text).join(" / ")]),
  );
}

describe(buildPreviewStatGroups, () => {
  it("hides core and defence stats below their thresholds", () => {
    const groups = buildPreviewStatGroups(
      withStats("poe1", {
        Armour: 4999,
        BlockChance: 29,
        ChaosResist: -60,
        ColdResist: 75,
        EnergyShield: 9,
        Evasion: 4999,
        FireResist: 75,
        Life: 3500,
        LightningResist: 75,
        Mana: 600,
        MeleeEvadeChance: 19,
        SpellBlockChance: 9,
        SpellSuppressionChance: 29,
        TotalEHP: 20_000,
        Ward: 99,
      }),
    );
    expect(groupValues(groups, "core")).toStrictEqual({
      Life: "3,500",
      Mana: "600",
      TotalEHP: "20,000",
    });
    expect(groupValues(groups, "defence")).toStrictEqual({
      Resistances: "75% / 75% / 75% / -60%",
    });
  });

  it("shows core and defence stats at or above their thresholds", () => {
    const groups = buildPreviewStatGroups(
      withStats("poe1", {
        Armour: 5000,
        BlockChance: 30,
        ChaosResist: 0,
        ColdResist: 75,
        EnergyShield: 10,
        Evasion: 5000,
        FireResist: 75,
        Life: 3500,
        LightningResist: 75,
        Mana: 600,
        MeleeEvadeChance: 20,
        SpellBlockChance: 10,
        SpellSuppressionChance: 30,
        Ward: 100,
      }),
    );
    expect(groupValues(groups, "core")).toStrictEqual({
      EnergyShield: "10",
      Life: "3,500",
      Mana: "600",
      Ward: "100",
    });
    expect(groupValues(groups, "defence")).toStrictEqual({
      Armour: "5,000",
      BlockChance: "30%",
      Evasion: "5,000",
      MeleeEvadeChance: "20%",
      Resistances: "75% / 75% / 75% / 0%",
      SpellBlockChance: "10%",
      SpellSuppressionChance: "30%",
    });
  });

  it("shows Ward, Spell Suppression, and choices only for PoE 1", () => {
    const groups = buildPreviewStatGroups(
      withStats(
        "poe1",
        { Life: 4000, SpellSuppressionChance: 100, Spirit: 100, Ward: 400 },
        { bandit: "Alira", pantheon_major: "Lunaris", pantheon_minor: "Gruthkul" },
      ),
    );
    expect(groupValues(groups, "core")).toStrictEqual({ Life: "4,000", Ward: "400" });
    expect(groupValues(groups, "defence")).toStrictEqual({ SpellSuppressionChance: "100%" });
    expect(groupValues(groups, "choices")).toStrictEqual({
      Bandit: "Help Alira",
      Pantheon: "Soul of Lunaris, Soul of Gruthkul",
    });
  });

  it("shows the saved Kill all bandit choice and omits unset pantheon gods", () => {
    const build = makeBuild("poe1", {
      bandit: "None",
      pantheon_major: "None",
      pantheon_minor: null,
    });
    const groups = buildPreviewStatGroups(build);
    expect(groupValues(groups, "choices")).toStrictEqual({ Bandit: "Kill all" });
  });

  it("shows Spirit and omits PoE 1 stats and choices for PoE 2", () => {
    const groups = buildPreviewStatGroups(
      withStats(
        "poe2",
        { Life: 2500, SpellSuppressionChance: 100, Spirit: 150, Ward: 400 },
        { bandit: "Oak", pantheon_major: "Solaris", pantheon_minor: "Yugul" },
      ),
    );
    expect(groupValues(groups, "core")).toStrictEqual({ Life: "2,500", Spirit: "150" });
    expect(groupValues(groups, "defence")).toStrictEqual({});
    expect(groupValues(groups, "choices")).toStrictEqual({});
  });

  it("formats infinite TotalEHP and omits NaN TotalEHP", () => {
    const infiniteGroups = buildPreviewStatGroups(
      withStats("poe1", { Life: 1000 }, { non_finite_stats: { TotalEHP: "inf" } }),
    );
    const nanGroups = buildPreviewStatGroups(
      withStats("poe1", { Life: 1000 }, { non_finite_stats: { TotalEHP: "nan" } }),
    );
    expect(groupValues(infiniteGroups, "core")).toStrictEqual({ Life: "1,000", TotalEHP: "inf" });
    expect(groupValues(nanGroups, "core")).toStrictEqual({ Life: "1,000" });
  });
});

describe(buildOffenceItems, () => {
  it("prefers Full DPS and formats crit stats when crit chance meets threshold", () => {
    const groups = buildPreviewStatGroups(
      withStats("poe1", {
        CombinedDPS: 100_000,
        CritChance: 48.25,
        CritMultiplier: 2.5,
        FullDPS: 250_000.5,
        HitChance: 100,
        Speed: 4.5,
      }),
    );
    expect(groupValues(groups, "offence")).toStrictEqual({
      CritChance: "48.25%",
      CritMultiplier: "250%",
      FullDPS: "250,000.5",
      HitChance: "100%",
      Speed: "4.5",
    });
  });

  it("uses minion offence stats when Full DPS is zero and hides sub-threshold crit", () => {
    const groups = buildPreviewStatGroups(
      withStats("poe1", {
        CombinedDPS: 500,
        FullDPS: 0,
        "Minion.CombinedDPS": 85_000,
        "Minion.CritChance": 12,
        "Minion.CritMultiplier": 1.5,
        "Minion.HitChance": 98,
        "Minion.Speed": 2.25,
      }),
    );
    expect(groupValues(groups, "offence")).toStrictEqual({
      HitChance: "98%",
      "Minion.CombinedDPS": "85,000.0",
      Speed: "2.25",
    });
  });

  it("uses the selected actor's sidebar Speed label for a triggered skill", () => {
    const build = demoBuild("poe1", true);
    const triggered = {
      ...playerSpeedRow(build),
      key: "Minion.Speed",
      label: "Effective Trigger Rate",
    };
    const minion = [{ blocks: [[triggered]], title: "Offence" }];
    const stats = { "Minion.Speed": 2.5, "Minion.TriggerTime": 0.4, Speed: 4 };
    const items = buildOffenceItems({ ...build, sidebar: { ...build.sidebar, minion } }, stats);
    expect(items.find((item) => item.key === "Speed")).toMatchObject({
      parts: [{ text: "2.5" }],
      title: "Effective Trigger Rate",
    });
  });
});
