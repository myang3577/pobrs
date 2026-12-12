// Test bodies read as one sequence of user steps. Indexes and counts read clearer as literals.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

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

/** The name of the build of a side, as its header shows it. */
function sideLabel(name: string): string {
  return within(side(name)).getByRole("heading", { level: 3 }).textContent;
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

  it("keeps a row with the same value whose breakdown differs", async () => {
    const client = await renderLoadedPoe1();
    const differences = vi.spyOn(client, "compareCalcsDifferences").mockResolvedValue(["Life"]);
    await openCalcsView();
    const life = await screen.findByRole("region", { name: "Life" });
    expect(within(life).getByRole("rowheader", { name: "Total" })).toBeInstanceOf(HTMLElement);
    expect(differences).toHaveBeenLastCalledWith(0, {}, {});
  });

  it("shows the breakdown of a hovered row for both builds", async () => {
    await renderLoadedPoe1();
    await openCalcsView();
    fireEvent.click(await screen.findByLabelText("Show only differences"));
    const life = await screen.findByRole("region", { name: "Life" });
    fireEvent.mouseEnter(within(life).getByRole("button", { name: "Total" }));
    const panel = await screen.findByRole("region", { name: "Stat Breakdown" });
    expect(within(panel).getByRole("heading", { name: "Total" })).toBeInstanceOf(HTMLElement);
    const names = ["Your build", "Compared build"].map((name) => `${sideLabel(name)}:`);
    await vi.waitFor(() => {
      expect(
        names.filter((name) => within(panel).queryAllByRole("heading", { name }).length === 0),
      ).toStrictEqual([]);
    });
    fireEvent.mouseLeave(within(life).getByRole("button", { name: "Total" }));
    expect(screen.queryByRole("region", { name: "Stat Breakdown" })).toBeNull();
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
