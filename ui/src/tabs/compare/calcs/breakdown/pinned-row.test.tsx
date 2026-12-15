// Hook results are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { act, renderHook } from "@testing-library/react";
import { describe, expect, it } from "vitest";
import type { CompareCalcRow } from "../calc-rows";
import type { RenderHookResult } from "@testing-library/react";
import { usePinnedRow } from "./use-pinned-row";

function row(label: string, cellId?: string): CompareCalcRow {
  // oxlint-disable-next-line unicorn/no-null -- rows keep the null color of the IPC views.
  return { cellId, color: null, compared: undefined, label, primary: undefined };
}

type PinnedRow = RenderHookResult<ReturnType<typeof usePinnedRow>, unknown>;

function pinnedOf({ result }: PinnedRow): CompareCalcRow | undefined {
  const [pinned] = result.current;
  return pinned;
}

function click(hook: PinnedRow, clicked: CompareCalcRow): void {
  const [, handlePin] = hook.result.current;
  act(() => {
    handlePin(clicked);
  });
}

describe(usePinnedRow, () => {
  it("pins a row in PoE 2, and unpins it on a click of it or of anything else", () => {
    const hook = renderHook(() => usePinnedRow(true));
    click(hook, row("Total", "Life"));
    expect(pinnedOf(hook)?.label).toBe("Total");
    click(hook, row("Total", "Life"));
    expect(pinnedOf(hook)).toBeUndefined();

    click(hook, row("Total", "Life"));
    act(() => {
      document.body.click();
    });
    expect(pinnedOf(hook)).toBeUndefined();

    click(hook, row("Regen"));
    expect(pinnedOf(hook)).toBeUndefined();
  });

  it("pins nothing in PoE 1", () => {
    const hook = renderHook(() => usePinnedRow(false));
    click(hook, row("Total", "Life"));
    expect(pinnedOf(hook)).toBeUndefined();
  });
});
