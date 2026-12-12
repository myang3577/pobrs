// Test bodies read as one sequence of user steps. Indexes and counts read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { openComparedView } from "../test-helpers";
import { renderLoadedPoe1 } from "../../../testing/test-support";

async function openCalcsView(): Promise<void> {
  await openComparedView("Calcs");
}

function side(name: string): HTMLElement {
  return screen.getByRole("region", { name });
}

describe("calcs comparison", () => {
  it("shows only the rows that differ, or all rows", async () => {
    await renderLoadedPoe1();
    await openCalcsView();
    const filter = await screen.findByLabelText<HTMLInputElement>("Show only differences");
    expect(filter.checked).toBe(true);
    await screen.findByText("No differences.");

    fireEvent.click(filter);
    const rows = await screen.findAllByRole("row");
    expect(rows.length).toBeGreaterThan(1);
    expect(screen.queryByText("No differences.")).toBeNull();
  });

  it("calculates each build with its own skill and mode", async () => {
    const client = await renderLoadedPoe1();
    const inspectPrimary = vi.spyOn(client, "inspectCalcs");
    const inspectCompared = vi.spyOn(client, "inspectComparedCalcs");
    await openCalcsView();

    fireEvent.change(within(side("Compared build")).getByLabelText("Calculation mode"), {
      target: { value: "unbuffed" },
    });
    await vi.waitFor(() => {
      expect(inspectCompared.mock.lastCall?.slice(0, 2)).toStrictEqual([0, { mode: "unbuffed" }]);
    });
    expect(inspectPrimary).not.toHaveBeenCalledWith({ mode: "unbuffed" });

    fireEvent.change(within(side("Your build")).getByLabelText("Calcs skill group"), {
      target: { value: "0" },
    });
    await vi.waitFor(() => {
      expect(inspectPrimary).toHaveBeenLastCalledWith({ group_index: 0 });
    });
  });
});
