import { change, finderMock, openFinder } from "./finder-test-support";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";

const DOUBLE_DAMAGE = /5% chance to deal Double Damage/u;

describe("timeless finder node filter", () => {
  it("sends the node distance of Filter Nodes", async () => {
    const mock = await finderMock();
    const search = vi
      .fn<IpcClient["findTimelessSeeds"]>()
      .mockImplementation(mock.findTimelessSeeds);
    await openFinder(search);
    change("Jewel Type", "2");
    fireEvent.click(await screen.findByRole("button", { name: DOUBLE_DAMAGE }));

    expect(screen.queryByLabelText("Node Distance")).toBeNull();
    fireEvent.click(screen.getByRole("checkbox", { name: "Only allocated nodes" }));
    change("Node Distance", "3");
    fireEvent.click(screen.getByRole("button", { name: "Search Seeds" }));

    expect(search).toHaveBeenCalledWith(
      expect.objectContaining({ allocated_only: true, node_distance: 3, protected_nodes: [] }),
    );
  });

  it("lists the allocated notables that Militant Faith can protect", async () => {
    await openFinder(vi.fn<IpcClient["findTimelessSeeds"]>());
    fireEvent.click(screen.getByRole("checkbox", { name: "Only allocated nodes" }));
    expect(screen.queryByRole("group", { name: /Protect allocated nodes/u })).toBeNull();

    change("Jewel Type", "4");
    const notable = await screen.findByRole("checkbox", { name: "notable 4" });
    fireEvent.click(notable);

    expect(notable).toHaveProperty("checked", true);
    expect(screen.getByRole("group", { name: /Protect allocated nodes/u })).toBeInstanceOf(
      HTMLElement,
    );
  });
});
