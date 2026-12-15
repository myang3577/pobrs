// Slider positions and rolls read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { ARMOUR, BENCH_LIFE, LIFE, STRENGTH } from "./affix-slot-fixture";
import { describe, expect, it } from "vitest";
import { groupLabel, rollPosition, slotGroups, tierAtRoll } from "./affix-slots";

describe("affix drop-down helpers", () => {
  it("offers the affix pools of the slot type, without bench crafts", () => {
    expect(slotGroups([LIFE, BENCH_LIFE, ARMOUR, STRENGTH], "prefix")).toStrictEqual([
      LIFE,
      ARMOUR,
    ]);
  });

  it("labels a group with tiers with # and a single tier with its lines", () => {
    expect(groupLabel(LIFE)).toBe("+# to maximum Life");
    expect(groupLabel(ARMOUR)).toBe("+(130-160) to Armour");
  });

  it("maps the Roll: slider to the tier from the lowest level and its roll", () => {
    expect(tierAtRoll(LIFE, 0.25)).toStrictEqual({ range: 0.5, tierId: "Life8" });
    expect(tierAtRoll(LIFE, 0.75)).toStrictEqual({ range: 0.5, tierId: "Life9" });
    expect(tierAtRoll(LIFE, 0)).toStrictEqual({ range: 0, tierId: "Life8" });
    expect(rollPosition(LIFE, "Life9", 0.5)).toBe(0.75);
    expect(rollPosition(LIFE, "Life8", 1)).toBe(0.5);
  });
});
