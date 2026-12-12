// Spec IDs, points, and gold read clearer as literals. Absent ascendancies are JSON null.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { TreeSpecRow, TreeSpecTooltip } from "../../../backend/types/tree/specs";
import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { TreeSpecHandlers } from "../../overlay/tools/TreeSpecBar";
import { TreeSpecManager } from "./TreeSpecManager";
import { createElement } from "react";

const LEVELING: TreeSpecRow = {
  ascendancy_name: null,
  class_name: "Marauder",
  id: 2,
  points_used: 12,
  title: "Leveling",
  version: "3.30",
  version_is_latest: true,
};

const ROWS: readonly TreeSpecRow[] = [
  {
    ascendancy_name: "Juggernaut",
    class_name: "Marauder",
    id: 1,
    points_used: 98,
    title: "Mapping",
    version: "3.28",
    version_is_latest: false,
  },
  LEVELING,
];

function handlers(): TreeSpecHandlers {
  const ok = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  return {
    active: 1,
    handleCreate: ok,
    handleDelete: ok,
    handleDuplicate: ok,
    handleMove: ok,
    handleRename: ok,
    handleSelect: ok,
    sets: [
      { id: 1, title: "Mapping" },
      { id: 2, title: "Leveling" },
    ],
  };
}

const SWITCH_TOOLTIP: TreeSpecTooltip = {
  jewel_sockets: 0,
  row: LEVELING,
  switch: {
    deltas: [],
    refund: { ascendancy_nodes: 2, gold: 12_345, passive_nodes: 1 },
  },
};

function renderManager(specs: TreeSpecHandlers): void {
  render(
    createElement(TreeSpecManager, {
      loadTooltip: vi.fn<() => Promise<TreeSpecTooltip>>().mockResolvedValue(SWITCH_TOOLTIP),
      onClose: vi.fn<() => void>(),
      revision: "0:0",
      rows: ROWS,
      specs,
      urlTools: undefined,
    }),
  );
}

describe(TreeSpecManager, () => {
  it("lists the specs like upstream and shows the respec gold of a switch", async () => {
    renderManager(handlers());
    const list = screen.getByRole("listbox", { name: "Passive trees" });
    const rows = within(list).getAllByRole("option");

    expect(rows.map((row) => row.textContent)).toStrictEqual([
      "[3.28] Mapping (Juggernaut, 98 points) (Current)",
      "Leveling (Marauder, 12 points)",
    ]);
    fireEvent.mouseEnter(
      within(list).getByRole("option", { name: "Leveling (Marauder, 12 points)" }),
    );
    const tooltip = await screen.findByRole("tooltip");
    expect(tooltip.textContent).toContain("12,345 Gold required to switch to this tree.");
    expect(tooltip.textContent).toContain("1 Passive node to be refunded.");
    expect(tooltip.textContent).toContain("2 Ascendancy nodes to be refunded.");
    expect(tooltip.textContent).toContain("Game Version: 3.30");
  });

  it("copies, renames, and activates the selected spec", async () => {
    const specs = handlers();
    renderManager(specs);
    const leveling = screen.getByRole("option", { name: "Leveling (Marauder, 12 points)" });

    fireEvent.click(leveling);
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    fireEvent.change(screen.getByLabelText("New title for Tree"), {
      target: { value: "Leveling 2" },
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Save" }));
      await Promise.resolve();
    });
    fireEvent.doubleClick(leveling);

    expect(specs.handleDuplicate).toHaveBeenCalledWith({
      activate: false,
      kind: "tree_spec",
      setId: 2,
      title: "Leveling 2",
    });
    expect(specs.handleSelect).toHaveBeenCalledWith(2);
  });
});
