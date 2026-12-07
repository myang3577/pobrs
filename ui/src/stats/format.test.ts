// Numeric format examples read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Non-finite stats arrive as `null` over IPC.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it } from "vitest";
import { statText, statTooltip } from "./stat-row";
import { STAT } from "./stat-catalog";
import { formatStat } from "./format";

describe(formatStat, () => {
  it("formats compact K, M, and B values above the 10,000 threshold", () => {
    expect(formatStat(9999, "int", true)).toBe("9,999");
    expect(formatStat(10_000, "int", true)).toBe("10.0K");
    expect(formatStat(450_200, "dec1", true)).toBe("450.2K");
    expect(formatStat(1_250_000, "dec1", true)).toBe("1.3M");
    expect(formatStat(1_200_000_000, "dec1", true)).toBe("1.2B");
  });

  it("keeps negative compact values, signed decimals, and non-finite outputs accurate", () => {
    expect(formatStat(-125_430, "dec1", true)).toBe("-125.4K");
    expect(formatStat(42.5, "signedDec1")).toBe("+42.5");
    expect(formatStat(-18.3, "signedDec1")).toBe("-18.3");
    expect(formatStat(Number.POSITIVE_INFINITY, "int", true)).toBe("∞");
    expect(formatStat(null, "int", true)).toBe("—");
  });

  it("normalizes negative zero and promotes compact unit rollover at 1000", () => {
    expect([
      formatStat(-0, "int"),
      formatStat(-0.04, "dec1"),
      formatStat(-0.04, "signedDec1"),
      formatStat(-0.001, "percent"),
      formatStat(-0.001, "ratio"),
    ]).toStrictEqual(["0", "0.0", "0.0", "0%", "0%"]);

    expect([
      formatStat(999_949, "int", true),
      formatStat(999_950, "int", true),
      formatStat(-999_950, "int", true),
      formatStat(999_949_999, "int", true),
      formatStat(999_950_000, "int", true),
      formatStat(-999_950_000, "int", true),
    ]).toStrictEqual(["999.9K", "1.0M", "-1.0M", "999.9M", "1.0B", "-1.0B"]);
  });
});

describe("catalog raw value keys", () => {
  it("keeps raw stat keys on shared catalog rows so Calcs cards are unaffected", () => {
    const rawRows = [
      STAT.blockChance,
      STAT.spellBlockChance,
      STAT.spellSuppressionChance,
      STAT.attackDodgeChance,
      STAT.spellDodgeChance,
      STAT.lifeRegen,
      STAT.manaRegen,
      STAT.energyShieldRegen,
    ];
    expect(rawRows.every((entry) => entry.valueKey === undefined)).toBe(true);
  });
});

describe(statTooltip, () => {
  it("returns the full exact string when compact mode shortens a stat", () => {
    const stats = { TotalDPS: 1_254_320.5 };

    expect(statText(stats, STAT.totalDps, true)).toBe("1.3M");
    expect(statTooltip(stats, STAT.totalDps, true)).toBe("1,254,320.5");
    expect(statTooltip(stats, STAT.totalDps, false)).toBeUndefined();
  });

  it("omits tooltips for stats that do not compact or stay below threshold", () => {
    const stats = { Armour: 45_000, Life: 4210 };

    expect(statText(stats, STAT.armour, true)).toBe("45,000");
    expect(statTooltip(stats, STAT.armour, true)).toBeUndefined();
    expect(statTooltip(stats, STAT.life, true)).toBeUndefined();
  });
});
