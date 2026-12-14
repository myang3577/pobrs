// Test inputs are character and area levels.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { experienceMultiplier, experienceMultiplierTooltip } from "./experience-multiplier";

describe("experience multiplier", () => {
  it("gives 100% inside the safe zone and decays outside it", () => {
    // At level 50: safeZone = 3 + floor(50/16) = 6, so levels 44..56 are 100%.
    expect(experienceMultiplier(50, 44)).toBe(1);
    expect(experienceMultiplier(50, 50)).toBe(1);
    expect(experienceMultiplier(50, 56)).toBe(1);
    expect(experienceMultiplier(50, 57)).toBeLessThan(1);
    expect(experienceMultiplier(50, 43)).toBeLessThan(1);
  });

  it("formats Tier labels from area level 68", () => {
    const level70 = experienceMultiplierTooltip(70);
    expect(level70).toContain("Experience multiplier:");
    expect(level70).toContain("68 (Tier 1): 100.0%");

    const level90 = experienceMultiplierTooltip(90);
    expect(level90).toContain("83 (Tier 16):");
    expect(experienceMultiplier(90, 83)).toBeLessThan(1);
  });

  it("applies high-level penalties from 95 and zeros out level 100", () => {
    // Level 95 applies the high-level penalty factor (0.935 / 1.1) on top of area diff penalty.
    expect(experienceMultiplier(95, 87)).toBeCloseTo(0.1269, 4);
    expect(experienceMultiplier(95, 87)).toBeLessThan(experienceMultiplier(94, 87));
    // Level 100 has zero multiplier, matching upstream Lua (`nil or 0`).
    expect(experienceMultiplierTooltip(100)).toBe("Experience multiplier:");
  });
});
