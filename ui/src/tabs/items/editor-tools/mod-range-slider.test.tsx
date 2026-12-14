// Ranges, percentages, and IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { ItemRollableMod } from "../../../backend/types";
import type { JSX } from "react";
import { ModRangeSlider } from "./ModRangeSlider";
import { createDeferred } from "../../../testing/test-support";

type CommitMod = (itemId: number, lineId: number, value: number) => Promise<boolean>;

function rollableMod(range: number): ItemRollableMod {
  return {
    line_id: 2,
    range,
    range_from_value: false,
    text: "+(40-80) to maximum Life",
    uses_legacy_mod_range: true,
  };
}

function row(range: number, onCommit: CommitMod): JSX.Element {
  return (
    <ModRangeSlider itemId={7} mod={rollableMod(range)} disabled={false} onCommit={onCommit} />
  );
}

function slider(): HTMLInputElement {
  return screen.getByLabelText<HTMLInputElement>("Modifier roll");
}

async function settle(): Promise<void> {
  await act(async () => {
    await Promise.resolve();
  });
}

describe(ModRangeSlider, () => {
  it("sends a roll again after Undo returns the server range without a remount", async () => {
    const onCommit = vi.fn<CommitMod>().mockResolvedValue(true);
    // Legacy `<ModRange>` edits keep the item text, so the row stays mounted across edits.
    const { rerender } = render(row(0.5, onCommit));
    fireEvent.change(slider(), { target: { value: "80" } });
    fireEvent.pointerUp(slider());
    await settle();
    rerender(row(0.8, onCommit));
    // Undo.
    rerender(row(0.5, onCommit));
    expect(slider().value).toBe("50");

    fireEvent.change(slider(), { target: { value: "80" } });
    fireEvent.blur(slider());
    expect(onCommit).toHaveBeenCalledTimes(2);
    expect(onCommit).toHaveBeenLastCalledWith(7, 2, 0.8);
  });

  it("sends a return to the committed roll while another roll is pending", () => {
    // The first edit stays pending.
    const onCommit = vi.fn<CommitMod>().mockReturnValue(createDeferred<boolean>().promise);
    render(row(0.5, onCommit));
    fireEvent.change(slider(), { target: { value: "80" } });
    fireEvent.pointerUp(slider());
    fireEvent.change(slider(), { target: { value: "50" } });
    fireEvent.pointerUp(slider());
    fireEvent.blur(slider());
    expect(onCommit.mock.calls).toStrictEqual([
      [7, 2, 0.8],
      [7, 2, 0.5],
    ]);
  });

  it("sends a roll again after its edit rejects", async () => {
    const onCommit = vi.fn<CommitMod>().mockRejectedValueOnce(new Error("edit failed"));
    onCommit.mockResolvedValue(true);
    render(row(0.5, onCommit));
    fireEvent.change(slider(), { target: { value: "80" } });
    fireEvent.pointerUp(slider());
    await settle();
    fireEvent.blur(slider());
    expect(onCommit.mock.calls).toStrictEqual([
      [7, 2, 0.8],
      [7, 2, 0.8],
    ]);
  });
});
