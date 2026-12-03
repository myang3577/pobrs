// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Non-finite stats arrive as null over IPC.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it } from "vitest";
import { formatStatDelta, statDelta } from "./stat-delta";

describe(formatStatDelta, () => {
  it("shows a signed change with its percentage", () => {
    expect(formatStatDelta(3000, 2876)).toStrictEqual({
      direction: "positive",
      text: "+124 (+4.3%)",
    });
    expect(formatStatDelta(1385, 1400)).toStrictEqual({
      direction: "negative",
      text: "-15 (-1.1%)",
    });
  });

  it("groups digits and keeps decimals of small changes", () => {
    expect(formatStatDelta(126_430.5, 125_000)).toStrictEqual({
      direction: "positive",
      text: "+1,431 (+1.1%)",
    });
    expect(formatStatDelta(6.5, 6).text).toBe("+0.5 (+8.3%)");
  });

  it("leaves out the percentage of a change from zero", () => {
    expect(formatStatDelta(40, 0).text).toBe("+40");
    expect(formatStatDelta(-5, 0)).toStrictEqual({ direction: "negative", text: "-5" });
  });

  it("measures the percentage against the size of a negative baseline", () => {
    expect(formatStatDelta(-20, -30).text).toBe("+10 (+33.3%)");
  });

  it("treats no change, float noise, and non-finite values as neutral", () => {
    const neutral = { direction: "neutral", text: "" };

    expect(formatStatDelta(5, 5)).toStrictEqual(neutral);
    expect(formatStatDelta(0.1 + 0.2, 0.3)).toStrictEqual(neutral);
    expect(formatStatDelta(Number.NaN, 5)).toStrictEqual(neutral);
    expect(formatStatDelta(Number.POSITIVE_INFINITY, 5)).toStrictEqual(neutral);
  });
});

describe(statDelta, () => {
  const stats = { Life: 110, Mana: 50, Missing: null, New: 7 };

  it("compares a stat with the baseline, and a missing baseline value counts as zero", () => {
    expect(statDelta(stats, { Life: 100, Mana: 50 }, "Life")?.text).toBe("+10 (+10%)");
    expect(statDelta(stats, { Life: 100, Mana: 50 }, "New")?.text).toBe("+7");
  });

  it("has nothing to show without a baseline, a change, or a finite value", () => {
    expect(statDelta(stats, undefined, "Life")).toBeUndefined();
    expect(statDelta(stats, { Life: 100, Mana: 50 }, "Mana")).toBeUndefined();
    expect(statDelta(stats, { Life: 100 }, "Unknown")).toBeUndefined();
    expect(statDelta({ TotalEHP: null }, { TotalEHP: "non-finite" }, "TotalEHP")).toBeUndefined();
    expect(statDelta({ Missing: null }, {}, "Missing")).toBeUndefined();
  });

  it("marks a move between a finite and a non-finite value with a neutral transition", () => {
    expect(statDelta({ TotalEHP: 50_000 }, { TotalEHP: "non-finite" }, "TotalEHP")).toStrictEqual({
      direction: "neutral",
      text: "∞ → 50,000",
    });
    expect(statDelta({ Missing: null }, { Missing: 50_000 }, "Missing")).toStrictEqual({
      direction: "neutral",
      text: "50,000 → ∞",
    });
    expect(statDelta({ Missing: null }, { Missing: -2.5 }, "Missing")?.text).toBe("-2.5 → ∞");
  });
});
