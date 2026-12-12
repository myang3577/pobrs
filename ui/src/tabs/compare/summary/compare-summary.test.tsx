// The first row and the first compared build read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";
import { openTab, renderLoadedPoe1 } from "../../../testing/test-support";
import type { IpcClient } from "../../../backend/types";

const OTHER_XML = '<PathOfBuilding><Build level="42"/></PathOfBuilding>';

async function compareWithImport(client: IpcClient): Promise<void> {
  await client.addComparedBuild(OTHER_XML, "Rival");
  openTab("Compare");
  await screen.findByRole("table", { name: "Compared stats" });
}

describe("compare summary", () => {
  it("shows the stats of both builds under their names", async () => {
    const client = await renderLoadedPoe1();
    await compareWithImport(client);
    const table = screen.getByRole("table", { name: "Compared stats" });
    const headers = within(table)
      .getAllByRole("columnheader")
      .map((cell) => cell.textContent);
    expect(headers).toStrictEqual(["Stat", "Your Build", "Rival", "Difference"]);
    expect(within(table).getAllByRole("rowheader", { name: /Life/u })[0]).toBeInstanceOf(
      HTMLElement,
    );
  });

  it("calculates the power report for the metric and the chosen changes", async () => {
    const client = await renderLoadedPoe1();
    const report = vi.spyOn(client, "comparePowerReport");
    await compareWithImport(client);
    expect(screen.getByText("Select a metric above to generate the power report.")).toBeInstanceOf(
      HTMLElement,
    );
    fireEvent.change(screen.getByLabelText("Power report metric"), { target: { value: "Life" } });
    await screen.findByText("No differences found.");
    expect(report).toHaveBeenLastCalledWith(0, "Life", {
      config: true,
      items: true,
      skill_gems: true,
      support_gems: true,
      tree: true,
    });
    fireEvent.click(screen.getByRole("checkbox", { name: "Tree:" }));
    await vi.waitFor(() => {
      expect(report).toHaveBeenLastCalledWith(0, "Life", expect.objectContaining({ tree: false }));
    });
  });
});
