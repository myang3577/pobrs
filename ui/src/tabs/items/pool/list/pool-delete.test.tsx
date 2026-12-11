// Item IDs are small literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  AMULET,
  ANDVARIUS,
  DOOM_LOOP,
  SOCKETED,
  poolItem,
  renderPool,
  rowInfo,
} from "./pool-list-fixture";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen } from "@testing-library/react";

describe("item pool set names", () => {
  it("shows the names of the item sets and tree specs that use an item", () => {
    const inSets = { ...DOOM_LOOP, used_in_sets: [1, 4] };
    const inSpec = { ...ANDVARIUS, used_in_specs: [2] };
    const equipped = { ...AMULET, used_in_sets: [1, 4] };
    renderPool({ items: [inSets, inSpec, equipped] });
    fireEvent.click(screen.getByRole("button", { name: "All Items" }));
    expect(rowInfo(inSets.title).textContent).toContain("In Set Default, Mapping");
    expect(rowInfo(inSpec.title).textContent).toContain("In Spec Bossing");
    expect(rowInfo(equipped.title).textContent).toContain("Sets: Default, Mapping");
  });
});

describe("item pool delete actions", () => {
  it("deletes only items that no item set or jewel socket uses after a confirm", async () => {
    const { handleDeleteItems: onDeleteItems } = renderPool();
    fireEvent.click(screen.getByRole("button", { name: "Delete Unused (4)" }));
    expect(onDeleteItems).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Confirm Delete?" }));
    await vi.waitFor(() => {
      expect(onDeleteItems.mock.calls).toStrictEqual([[[1, 2, 3, 6]]]);
    });
  });

  it("deletes all items after a confirm", async () => {
    const { handleDeleteItems: onDeleteItems } = renderPool();
    fireEvent.click(screen.getByRole("button", { name: "Delete All (6)" }));
    expect(onDeleteItems).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Delete all items in this build?" }));
    await vi.waitFor(() => {
      expect(onDeleteItems.mock.calls).toStrictEqual([[[1, 2, 3, 4, 5, 6]]]);
    });
  });

  it("cancels the confirm step", () => {
    const { handleDeleteItems: onDeleteItems } = renderPool();
    fireEvent.click(screen.getByRole("button", { name: "Delete Unused (4)" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onDeleteItems).not.toHaveBeenCalled();
  });

  it("disables the action when every item is in use, including jewels in inactive tree specs", () => {
    const inactiveJewel = poolItem({
      base: "Crimson Jewel",
      id: 7,
      isJewel: true,
      name: "Spec Two Eye",
      rarity: "RARE",
      usedInSpecs: [2],
    });
    renderPool({ items: [AMULET, SOCKETED, inactiveJewel] });
    expect(screen.queryByRole("list", { name: "Pool items" })?.textContent).toBe("");
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Delete Unused (0)" }).disabled,
    ).toBe(true);
  });

  it("resets an armed confirmation when the unused item list changes", () => {
    const { rerender } = renderPool({ items: [DOOM_LOOP, ANDVARIUS] });
    fireEvent.click(screen.getByRole("button", { name: "Delete Unused (2)" }));
    expect(screen.getByRole("button", { name: "Confirm Delete?" })).toBeDefined();
    rerender({ items: [DOOM_LOOP] });
    expect(screen.queryByRole("button", { name: "Confirm Delete?" })).toBeNull();
    expect(screen.getByRole("button", { name: "Delete Unused (1)" })).toBeDefined();
  });
});
