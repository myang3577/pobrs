// Allocation modes and weapon set counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { stepAllocMode } from "./alloc-mode-wheel";

describe(stepAllocMode, () => {
  it("steps up to the last weapon set", () => {
    const up = [stepAllocMode(0, 1, 2), stepAllocMode(1, 1, 2), stepAllocMode(2, 1, 2)];
    expect(up).toStrictEqual([1, 2, 2]);
    expect(stepAllocMode(2, 1, 3)).toBe(3);
  });

  it("steps down to main", () => {
    expect([stepAllocMode(1, -1, 2), stepAllocMode(0, -1, 2)]).toStrictEqual([0, 0]);
  });
});
