// Item IDs are small literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  AMULET,
  ANDVARIUS,
  AXE,
  DOOM_LOOP,
  PLAIN_SASH,
  SOCKETED,
  poolToolbarButtonLabels,
  renderPool,
  rowButton,
  waitForIdlePoolToolbar,
} from "./pool-list-fixture";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

function rowTitles(): readonly string[] {
  const list = screen.getByRole("list", { name: "Pool items" });
  return within(list)
    .queryAllByRole("listitem")
    .map((row) => row.querySelector(".item-list-name")?.textContent ?? "");
}

/** The rows that the pool shows for the loadout `value`. */
function rowsOfLoadout(value: string): readonly string[] {
  fireEvent.change(screen.getByLabelText("Filter item pool by loadout"), { target: { value } });
  return rowTitles();
}

describe("item pool toolbar and sort", () => {
  it("shows loadout filter, Sort, Del Unused, Del All, and Delete in upstream order", async () => {
    const { handleSortItems } = renderPool();
    expect(poolToolbarButtonLabels()).toStrictEqual(["Sort", "Del Unused", "Del All", "Delete"]);

    fireEvent.click(screen.getByRole("button", { name: "Sort" }));
    await vi.waitFor(() => {
      expect(handleSortItems.mock.calls).toStrictEqual([[]]);
    });
  });

  it("defaults to Any Loadout (all items) and filters Current Loadout, Unused Items, and sets", () => {
    renderPool();
    expect({
      all: rowTitles(),
      current: rowsOfLoadout("Current Loadout"),
      defaultSet: rowsOfLoadout("Default"),
      mapping: rowsOfLoadout("Mapping"),
      restored: rowsOfLoadout("Any Loadout").length,
      unused: rowsOfLoadout("Unused Items"),
    }).toStrictEqual({
      all: [
        DOOM_LOOP.title,
        ANDVARIUS.title,
        PLAIN_SASH.title,
        AMULET.title,
        SOCKETED.title,
        AXE.title,
      ],
      current: [AMULET.title, SOCKETED.title],
      defaultSet: [AMULET.title],
      mapping: [],
      restored: 6,
      unused: [DOOM_LOOP.title, ANDVARIUS.title, PLAIN_SASH.title, AXE.title],
    });
  });
});

describe("item pool Ctrl+click equip and double-click edit", () => {
  it("equips on Ctrl+click, equips to second slot on Ctrl+Shift+click, and unequips if already equipped", async () => {
    const { handleEquipPoolItem, handleUnequipSlot } = renderPool();

    fireEvent.click(rowButton(DOOM_LOOP.title), { ctrlKey: true });
    await vi.waitFor(() => {
      expect(handleEquipPoolItem).toHaveBeenCalledWith(1, "Ring 1");
    });

    await waitForIdlePoolToolbar();
    fireEvent.click(rowButton(DOOM_LOOP.title), { ctrlKey: true, shiftKey: true });
    await vi.waitFor(() => {
      expect(handleEquipPoolItem).toHaveBeenLastCalledWith(1, "Ring 2");
    });

    await waitForIdlePoolToolbar();
    fireEvent.click(rowButton(AMULET.title), { ctrlKey: true });
    await vi.waitFor(() => {
      expect(handleUnequipSlot).toHaveBeenCalledWith("Amulet");
    });
  });

  it("equips weapons into the active weapon set", async () => {
    const { handleEquipPoolItem } = renderPool({ weaponSet: 2 });
    fireEvent.click(rowButton(AXE.title), { ctrlKey: true });
    await vi.waitFor(() => {
      expect(handleEquipPoolItem).toHaveBeenCalledWith(6, "Weapon 1 Swap");
    });
  });

  it("opens the editor on double-click and ignores Ctrl+click when read-only", () => {
    const { handleEquipPoolItem, rerender } = renderPool();
    fireEvent.click(rowButton(DOOM_LOOP.title));
    expect(screen.queryByLabelText("Edit pool item text")).toBeNull();
    fireEvent.doubleClick(rowButton(DOOM_LOOP.title));
    expect(screen.getByLabelText("Edit pool item text")).toBeDefined();

    rerender({ canEdit: false });
    fireEvent.click(rowButton(ANDVARIUS.title), { ctrlKey: true });
    expect(handleEquipPoolItem).not.toHaveBeenCalled();
  });
});
