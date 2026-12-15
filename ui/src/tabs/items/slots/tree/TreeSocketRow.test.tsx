// Node and item IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// A null item ID empties the socket over IPC.
/* oxlint-disable unicorn/no-null */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { BuildView } from "../../../../backend/types";
import type { TreeSlotTools } from "../../layout/items-tab-props";
import { TreeSocketRow } from "./TreeSocketRow";
import { demoBuild } from "../../../../backend/mock-demo";
import { itemCopyTarget } from "../../card/clipboard/item-clipboard";

const SOCKET = {
  item_id: 10,
  item_title: "Brood Eye — Cobalt Jewel",
  node_id: 26_725,
  node_name: "Jewel Socket",
};
const EMPTY_SOCKET = { ...SOCKET, item_id: null, item_title: null };
const BUILD: BuildView = { ...demoBuild("poe1", false), jewel_sockets: [SOCKET] };
const NO_TREE = {
  assetManifest: undefined,
  assetRevision: 0,
  exportActiveTreeUrl: vi.fn<() => Promise<string>>(),
  listTreeSpecRows: vi.fn<TreeSlotTools["listTreeSpecRows"]>(),
  tree: undefined,
} as const;

function renderFilledRow(): void {
  render(
    <TreeSocketRow
      build={BUILD}
      index={1}
      socket={SOCKET}
      socketed={new Set([10])}
      treeTools={NO_TREE}
      onSetJewel={vi.fn<(nodeId: number, itemId: number | null) => Promise<boolean>>()}
      onOpenItem={vi.fn<(itemId: number) => void>()}
    />,
  );
}

describe(TreeSocketRow, () => {
  it("labels the socket by its place and lists None and the jewels of the build", () => {
    const onSetJewel = vi.fn<(nodeId: number, itemId: number | null) => Promise<boolean>>();
    render(
      <TreeSocketRow
        build={BUILD}
        index={2}
        socket={EMPTY_SOCKET}
        socketed={new Set([10])}
        treeTools={NO_TREE}
        onSetJewel={onSetJewel}
        onOpenItem={vi.fn<(itemId: number) => void>()}
      />,
    );
    expect(screen.getByText("Socket #2:")).toBeDefined();
    const select = screen.getByRole<HTMLSelectElement>("combobox", {
      name: "Socket #2: Jewel Socket",
    });
    const labels = within(select)
      .getAllByRole("option")
      .map((option) => option.textContent);
    expect(labels[0]).toBe("None");
    expect(labels[1]).toBe("Brood Eye — Cobalt Jewel (equipped)");
    fireEvent.change(select, { target: { value: "11" } });
    fireEvent.change(select, { target: { value: "" } });
    expect(onSetJewel.mock.calls).toStrictEqual([
      [26_725, 11],
      [26_725, null],
    ]);
  });

  it("shows the socketed jewel without the equipped mark", () => {
    renderFilledRow();
    const select = screen.getByRole<HTMLSelectElement>("combobox", {
      name: "Socket #1: Jewel Socket",
    });
    expect(select.value).toBe("10");
    expect(select.selectedOptions[0]?.textContent).toBe("Brood Eye — Cobalt Jewel");
  });

  it("shows the card of the socketed jewel on hover and makes it the copy target", () => {
    renderFilledRow();
    const select = screen.getByRole("combobox", { name: "Socket #1: Jewel Socket" });
    fireEvent.mouseEnter(select);
    const card = within(screen.getByRole("tooltip")).getByLabelText("Item tooltip");
    expect(within(card).getByText("Brood Eye")).toBeDefined();
    expect(itemCopyTarget()).toContain("Brood Eye");
    fireEvent.mouseLeave(select);
    expect(screen.queryByRole("tooltip")).toBeNull();
    expect(itemCopyTarget()).toBeUndefined();
  });
});
