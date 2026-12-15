// Spec IDs, points, and gold read clearer as literals. Absent ascendancies are JSON null.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import { act, fireEvent, render, screen, within } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import type { TreeSpecHandlers } from "../../overlay/tools/TreeSpecBar";
import { TreeSpecManager } from "./TreeSpecManager";
import type { TreeSpecRow } from "../../../backend/types/tree/specs";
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
      { id: 1, older_version: null, title: "Mapping" },
      { id: 2, older_version: null, title: "Leveling" },
    ],
  };
}

function renderManager(specs: TreeSpecHandlers): void {
  render(
    createElement(TreeSpecManager, {
      onClose: vi.fn<() => void>(),
      rows: ROWS,
      specs,
      urlTools: undefined,
    }),
  );
}

describe(TreeSpecManager, () => {
  it("lists the specs with points and current status, without tooltips", () => {
    renderManager(handlers());
    const list = screen.getByRole("listbox", { name: "Passive Trees" });
    const rows = within(list).getAllByRole("option");

    expect(rows.map((row) => row.textContent)).toStrictEqual([
      "[3.28] Mapping (Juggernaut, 98 points) (Current)",
      "Leveling (Marauder, 12 points)",
    ]);
    fireEvent.mouseEnter(
      within(list).getByRole("option", { name: "Leveling (Marauder, 12 points)" }),
    );
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("copies, renames, and activates the selected spec", async () => {
    const specs = handlers();
    renderManager(specs);
    const leveling = screen.getByRole("option", { name: "Leveling (Marauder, 12 points)" });

    fireEvent.click(leveling);
    fireEvent.click(screen.getByRole("button", { name: "Copy" }));
    fireEvent.change(screen.getByLabelText("Enter name for this passive tree:"), {
      target: { value: "Leveling 2" },
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Save" }));
      await Promise.resolve();
    });
    fireEvent.doubleClick(screen.getByRole("option", { name: "Leveling (Marauder, 12 points)" }));

    expect(specs.handleDuplicate).toHaveBeenCalledWith({
      activate: false,
      kind: "tree_spec",
      setId: 2,
      title: "Leveling 2",
    });
    expect(specs.handleSelect).toHaveBeenCalledWith(2);
  });

  it("runs F2 on the newly created tree even when Copy has focus", async () => {
    const base = handlers();
    const { rerender } = render(
      createElement(TreeSpecManager, {
        onClose: vi.fn<() => void>(),
        rows: ROWS,
        specs: base,
        urlTools: undefined,
      }),
    );
    fireEvent.click(screen.getByRole("button", { name: "New" }));
    fireEvent.change(screen.getByLabelText("Enter name for this passive tree:"), {
      target: { value: "Endgame" },
    });
    await act(async () => {
      fireEvent.click(screen.getByRole("button", { name: "Save" }));
      await Promise.resolve();
    });
    rerender(
      createElement(TreeSpecManager, {
        onClose: vi.fn<() => void>(),
        rows: [...ROWS, { ...LEVELING, id: 3, title: "Endgame" }],
        specs: { ...base, sets: [...base.sets, { id: 3, older_version: null, title: "Endgame" }] },
        urlTools: undefined,
      }),
    );
    expect(
      screen
        .getByRole("option", { name: "Endgame (Marauder, 12 points)" })
        .getAttribute("aria-selected"),
    ).toBe("true");
    fireEvent.keyDown(screen.getByRole("button", { name: "Copy" }), { key: "F2" });
    expect(screen.getByLabelText<HTMLInputElement>("Enter name for this passive tree:").value).toBe(
      "Endgame",
    );
  });
});
