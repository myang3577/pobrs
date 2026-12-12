// Null values mirror Rust, and the levels read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { GemState, GemTooltip } from "../../../backend/types/gems";
import { describe, expect, it } from "vitest";
import { inactiveReason, levelLines, qualityLines } from "./gem-state-format";

const TOOLTIP: GemTooltip = {
  color: "int",
  effects: [],
  gem_id: null,
  is_support: false,
  level: 20,
  max_level: 20,
  name: "Arc",
  quality: 10,
  requirements: { dex: 0, int: 0, level: 1, str: 0 },
  skill_id: "Arc",
  state: null,
  tags: [],
};

const STATE: GemState = {
  inactive: null,
  level: 22,
  level_bonuses: [
    { amount: 3, source: "modifiers" },
    { amount: -1, source: "corruption" },
  ],
  quality: 15,
  quality_bonuses: [{ amount: 5, source: "supports" }],
  supporting: [],
};

describe("gem state text", () => {
  it("shows only the level and the quality of a gem that is in no group", () => {
    expect(levelLines(TOOLTIP)).toStrictEqual(["Level: 20 / 20"]);
    expect(qualityLines(TOOLTIP)).toStrictEqual(["Quality: +10%"]);
    expect(inactiveReason(TOOLTIP)).toBeUndefined();
  });

  it("shows the bonuses of a gem of a build", () => {
    const tooltip = { ...TOOLTIP, state: STATE };
    expect(levelLines(tooltip)).toStrictEqual([
      "Level: 22",
      "20 / 20 Levels from Gem",
      "+3 Levels from Modifiers",
      "-1 Levels from Corruption",
    ]);
    expect(qualityLines(tooltip)).toStrictEqual(["Quality: +10%", "+5% Quality from Supports"]);
  });

  it("shows that the skill does not have more levels", () => {
    const tooltip = { ...TOOLTIP, state: { ...STATE, level: 21 } };
    expect(levelLines(tooltip).at(-1)).toBe("Limited to Level 21");
  });

  it("shows why a gem does nothing", () => {
    const tooltip: GemTooltip = { ...TOOLTIP, state: { ...STATE, inactive: "superseded" } };
    expect(inactiveReason(tooltip)).toBe("Superseded by another support gem");
  });
});
