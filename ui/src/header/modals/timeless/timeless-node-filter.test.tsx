// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements */

// Each test renders once, so inline prop objects cost nothing.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { IpcClient } from "../../../backend/types";
import type { TimelessFinderActions } from "./TimelessFinderButton";
import { TimelessFinderButton } from "./TimelessFinderButton";
import { createMockClient } from "../../../backend/mock-backend";

const DOUBLE_DAMAGE = /5% chance to deal Double Damage/u;
const APPLIED = undefined;

async function openFinder(search: IpcClient["findTimelessSeeds"]): Promise<void> {
  const mock = createMockClient();
  await mock.loadGameData("poe1", "/data");
  await mock.importBuild("<PathOfBuilding/>");
  const actions: TimelessFinderActions = {
    findTimelessSeeds: search,
    onApply: vi.fn<TimelessFinderActions["onApply"]>().mockResolvedValue(APPLIED),
    timelessFinderCatalog: mock.timelessFinderCatalog,
  };
  render(<TimelessFinderButton actions={actions} buildScope="first" game="poe1" />);
  fireEvent.click(screen.getByRole("button", { name: "Find Timeless Jewel" }));
  await screen.findByRole("option", { name: "Lethal Pride" });
}

function change(label: string, value: string): void {
  fireEvent.change(screen.getByLabelText(label), { target: { value } });
}

describe("timeless finder node filter", () => {
  it("sends the node distance of Filter Nodes", async () => {
    const mock = createMockClient();
    await mock.loadGameData("poe1", "/data");
    await mock.importBuild("<PathOfBuilding/>");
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
