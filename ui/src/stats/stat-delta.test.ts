// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Non-finite stats arrive as null over IPC.
/* oxlint-disable unicorn/no-null */

// Table rows are plain objects that the rule takes for mutable.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it } from "vitest";
import { formatStatDelta, plainStat, statDelta } from "./stat-delta";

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
    expect(statDelta(stats, { Life: 100, Mana: 50 }, plainStat("Life"))?.text).toBe("+10 (+10%)");
    expect(statDelta(stats, { Life: 100, Mana: 50 }, plainStat("New"))?.text).toBe("+7");
  });

  it("has nothing to show without a baseline, a change, or a finite value", () => {
    expect(statDelta(stats, undefined, plainStat("Life"))).toBeUndefined();
    expect(statDelta(stats, { Life: 100, Mana: 50 }, plainStat("Mana"))).toBeUndefined();
    expect(statDelta(stats, { Life: 100 }, plainStat("Unknown"))).toBeUndefined();
    const infinite = { TotalEHP: Number.POSITIVE_INFINITY };
    expect(statDelta(infinite, infinite, plainStat("TotalEHP"))).toBeUndefined();
    expect(statDelta({ Missing: null }, {}, plainStat("Missing"))).toBeUndefined();
  });

  it("has nothing to show when a non-finite stat stays the same", () => {
    expect(
      statDelta({ Stat: Number.NaN }, { Stat: Number.NaN }, plainStat("Stat")),
    ).toBeUndefined();
    expect(statDelta({ Stat: null }, { Stat: Number.NaN }, plainStat("Stat"))).toBeUndefined();
    expect(statDelta({ Stat: -Infinity }, { Stat: -Infinity }, plainStat("Stat"))).toBeUndefined();
  });

  const INF = Number.POSITIVE_INFINITY;
  const NEG_INF = Number.NEGATIVE_INFINITY;

  it.each([
    { current: 50_000, previous: INF, text: "inf → 50,000" },
    { current: 50_000, previous: NEG_INF, text: "-inf → 50,000" },
    { current: 50_000, previous: Number.NaN, text: "nan → 50,000" },
    { current: INF, previous: 50_000, text: "50,000 → inf" },
    { current: NEG_INF, previous: -2.5, text: "-2.5 → -inf" },
    { current: Number.NaN, previous: 50_000, text: "50,000 → nan" },
    { current: NEG_INF, previous: INF, text: "inf → -inf" },
    { current: Number.NaN, previous: INF, text: "inf → nan" },
    { current: INF, previous: NEG_INF, text: "-inf → inf" },
    { current: INF, previous: Number.NaN, text: "nan → inf" },
  ])(
    "marks a move from $previous to $current as a neutral transition",
    ({ current, previous, text }) => {
      expect(statDelta({ Stat: current }, { Stat: previous }, plainStat("Stat"))).toStrictEqual({
        direction: "neutral",
        text,
      });
    },
  );
});
