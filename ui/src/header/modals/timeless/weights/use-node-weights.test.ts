// @vitest-environment jsdom

// Test bodies read as one sequence of user steps, and weights read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers, vitest/max-expects */

import { act, renderHook } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { TimelessModOption } from "../../../../backend/types";
import { useNodeWeights } from "./use-node-weights";

const MODS: readonly TimelessModOption[] = [
  { id: "two", is_replacement: false, name: "Two", stat_lines: ["+1 to A", "+1 to B"] },
  { id: "one", is_replacement: true, name: "One", stat_lines: ["+1 to C"] },
];
const GLORIOUS_VANITY = 1;

describe(useNodeWeights, () => {
  it("weighs the second stat of a passive that has one and writes its row", () => {
    const onText = vi.fn<(text: string) => void>();
    const { result, rerender } = renderHook(
      ({ text }: { readonly text: string }) =>
        useNodeWeights(MODS, GLORIOUS_VANITY, { onText, text }),
      { initialProps: { text: "" } },
    );
    act(() => {
      result.current.handleSelect("two");
    });
    expect(result.current.secondaryEnabled).toBe(true);
    expect(onText).toHaveBeenLastCalledWith("two, 1, 1, 0");
    rerender({ text: "two, 1, 1, 0" });
    act(() => {
      result.current.handleWeights({ secondary: 3 });
    });
    expect(onText).toHaveBeenLastCalledWith("two, 1, 3, 0");

    act(() => {
      result.current.handleSelect("one");
    });
    expect(result.current.secondaryEnabled).toBe(false);
    expect(result.current.weights.secondary).toBe(0);
    expect(onText).toHaveBeenLastCalledWith("two, 1, 1, 0\none, 1, 0, 0");
    act(() => {
      result.current.handleSelect("");
    });
    expect(result.current.selected).toBeUndefined();
  });
});
