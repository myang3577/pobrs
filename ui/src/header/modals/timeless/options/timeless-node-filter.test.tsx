// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

import { change, finderMock, openFinder } from "../finder-test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import type { IpcClient } from "../../../../backend/types";

describe("timeless finder node filter", () => {
  it("sends the node distance of Filter Nodes", async () => {
    const mock = await finderMock();
    const search = vi
      .fn<IpcClient["findTimelessSeeds"]>()
      .mockImplementation(mock.findTimelessSeeds);
    await openFinder(search);
    change("Jewel Type:", "2");
    await screen.findByRole("option", { name: "Double Damage" });
    change("Search for Node:", "karui_notable_double_damage");

    expect(screen.queryByLabelText("Node Distance:")).toBeNull();
    fireEvent.click(screen.getByRole("checkbox", { name: "Filter Nodes:" }));
    change("Node Distance:", "3");
    fireEvent.click(screen.getByRole("button", { name: "Search" }));

    expect(search).toHaveBeenCalledWith(
      expect.objectContaining({ allocated_only: true, node_distance: 3, protected_nodes: [] }),
    );
  });

  it("lists the allocated notables that Militant Faith can protect", async () => {
    await openFinder(vi.fn<IpcClient["findTimelessSeeds"]>());
    fireEvent.click(screen.getByRole("checkbox", { name: "Filter Nodes:" }));
    expect(screen.queryByRole("group", { name: /Protect allocated nodes/u })).toBeNull();

    change("Jewel Type:", "4");
    const notable = await screen.findByRole("checkbox", { name: "notable 4" });
    fireEvent.click(notable);

    expect(notable).toHaveProperty("checked", true);
    expect(screen.getByRole("group", { name: /Protect allocated nodes/u })).toBeInstanceOf(
      HTMLElement,
    );
    expect(screen.getByLabelText("First Devotion modifier")).toBeInstanceOf(HTMLElement);
    fireEvent.click(screen.getByRole("button", { name: "Reset" }));
    expect(notable).toHaveProperty("checked", false);
  });
});
