// Item IDs are small literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  AMULET,
  ANDVARIUS,
  AXE,
  DOOM_LOOP,
  PLAIN_SASH,
  renderPool,
  rowInfo,
} from "./pool-list-fixture";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

function rowTitles(): readonly string[] {
  const list = screen.getByRole("list", { name: "Pool items" });
  return within(list)
    .queryAllByRole("listitem")
    .map((row) => row.querySelector(".item-pool-info button")?.textContent ?? "");
}

function sortBy(value: string): void {
  fireEvent.change(screen.getByLabelText("Sort item pool"), { target: { value } });
}

describe("item pool sort", () => {
  it("keeps the pool order by default and sorts by name", () => {
    renderPool();
    expect(rowTitles()).toStrictEqual([
      DOOM_LOOP.title,
      ANDVARIUS.title,
      PLAIN_SASH.title,
      AXE.title,
    ]);
    sortBy("name");
    expect(rowTitles()).toStrictEqual([
      ANDVARIUS.title,
      DOOM_LOOP.title,
      PLAIN_SASH.title,
      AXE.title,
    ]);
  });

  it("sorts by base and by rarity from unique to normal", () => {
    renderPool();
    sortBy("base");
    expect(rowTitles()).toStrictEqual([
      ANDVARIUS.title,
      PLAIN_SASH.title,
      DOOM_LOOP.title,
      AXE.title,
    ]);
    sortBy("rarity");
    expect(rowTitles()).toStrictEqual([
      ANDVARIUS.title,
      DOOM_LOOP.title,
      AXE.title,
      PLAIN_SASH.title,
    ]);
  });
});

/** The rows that the pool shows for the loadout `value`. */
function rowsOfLoadout(value: string): readonly string[] {
  fireEvent.change(screen.getByLabelText("Filter item pool by loadout"), { target: { value } });
  return rowTitles();
}

describe("item pool loadout filter", () => {
  it("shows the items of the current loadout or of a set by its name", () => {
    renderPool();
    fireEvent.click(screen.getByRole("button", { name: "All Items" }));
    expect(rowsOfLoadout("Current Loadout")).toStrictEqual([AMULET.title]);
    expect(rowsOfLoadout("Mapping")).toStrictEqual([]);
    expect(rowsOfLoadout("Default")).toStrictEqual([AMULET.title]);
    expect(rowsOfLoadout("Any Loadout")).toHaveLength(6);
  });
});

describe("item pool Ctrl+click quick-equip", () => {
  it("equips into the first empty compatible slot on Ctrl+click and Cmd+click", async () => {
    const { handleEquipPoolItem: onEquipPoolItem } = renderPool();
    expect(rowInfo(DOOM_LOOP.title).title).toBe("Ctrl+click to quick-equip into Ring 1");
    fireEvent.click(screen.getByRole("button", { name: DOOM_LOOP.title }), { ctrlKey: true });
    await vi.waitFor(() => {
      expect(onEquipPoolItem).toHaveBeenCalledWith(1, "Ring 1");
    });
    // The pool takes one edit at a time.
    await vi.waitFor(() => {
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: /^Delete Unused/u }).disabled,
      ).toBe(false);
    });
    fireEvent.click(screen.getByRole("button", { name: PLAIN_SASH.title }), { metaKey: true });
    await vi.waitFor(() => {
      expect(onEquipPoolItem).toHaveBeenLastCalledWith(3, "Belt");
    });
  });

  it("equips weapons into the active weapon set", async () => {
    const { handleEquipPoolItem: onEquipPoolItem } = renderPool({ useSecondWeaponSet: true });
    fireEvent.click(screen.getByRole("button", { name: AXE.title }), { ctrlKey: true });
    await vi.waitFor(() => {
      expect(onEquipPoolItem).toHaveBeenCalledWith(6, "Weapon 1 Swap");
    });
  });

  it("does not equip on plain, extra-modifier, or read-only clicks", () => {
    const { handleEquipPoolItem: onEquipPoolItem, rerender } = renderPool();
    const ring = screen.getByRole("button", { name: DOOM_LOOP.title });
    fireEvent.click(ring, { ctrlKey: true, shiftKey: true });
    fireEvent.click(ring, { altKey: true, ctrlKey: true });
    fireEvent.click(screen.getByRole("button", { name: ANDVARIUS.title }));
    rerender({ canEdit: false });
    expect(rowInfo(DOOM_LOOP.title).title).toBe("");
    fireEvent.click(ring, { ctrlKey: true });
    expect(onEquipPoolItem).not.toHaveBeenCalled();
  });
});
