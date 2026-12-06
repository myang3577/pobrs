// Deltas and values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  deltaDirection,
  formatCompact,
  formatRelativeDelta,
  formatSignedDelta,
} from "./format-rank";
import { describe, expect, it } from "vitest";

describe("rank delta format", () => {
  it.each([
    [142_300, "+142.3k", "positive"],
    [-1200, "-1.2k", "negative"],
    [0, "0", "neutral"],
    [-0, "0", "neutral"],
    [0.04, "0", "neutral"],
    [-0.04, "0", "neutral"],
    [12.34, "+12.3", "positive"],
    [999.96, "+1.0k", "positive"],
    [999_960, "+1.0M", "positive"],
    [2_500_000, "+2.5M", "positive"],
    [Number.NaN, "—", "neutral"],
  ])("formats the absolute delta %d as %s (%s)", (delta, text, direction) => {
    const formatted = formatSignedDelta(delta);
    expect(formatted).toBe(text);
    expect(deltaDirection(formatted)).toBe(direction);
  });

  it.each([
    [0.125, "+12.5%", "positive"],
    [-0.03, "-3.0%", "negative"],
    [0, "0.0%", "neutral"],
    [0.0001, "0.0%", "neutral"],
    [-0.0001, "0.0%", "neutral"],
    [-0.0004, "0.0%", "neutral"],
    [1e308, "—", "neutral"],
  ])("formats the relative delta %d as %s (%s)", (relative, text, direction) => {
    const formatted = formatRelativeDelta(relative);
    expect(formatted).toBe(text);
    expect(deltaDirection(formatted)).toBe(direction);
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
