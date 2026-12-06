// Deltas and values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { formatCompact, formatRelativeDelta, formatSignedDelta } from "./format-rank";

describe("rank delta format", () => {
  it.each([
    [142_300, "+142.3k"],
    [-1200, "-1.2k"],
    [0, "+0"],
    [-0, "+0"],
    [-0.04, "+0"],
    [12.34, "+12.3"],
    [999.96, "+1.0k"],
    [999_960, "+1.0M"],
    [2_500_000, "+2.5M"],
    [Number.NaN, "—"],
  ])("formats the absolute delta %d as %s", (delta, text) => {
    expect(formatSignedDelta(delta)).toBe(text);
  });

  it.each([
    [0.125, "+12.5%"],
    [-0.03, "-3.0%"],
    [0, "+0.0%"],
    [-0.0004, "+0.0%"],
    [1e308, "—"],
  ])("formats the relative delta %d as %s", (relative, text) => {
    expect(formatRelativeDelta(relative)).toBe(text);
  });

  it.each([
    [-1500, "-1.5k"],
    [-0.04, "0"],
    [999.94, "999.9"],
    [999.96, "1.0k"],
    [999_960, "1.0M"],
    [Number.POSITIVE_INFINITY, "—"],
  ])("formats the compact value %d as %s", (value, text) => {
    expect(formatCompact(value)).toBe(text);
  });
});
