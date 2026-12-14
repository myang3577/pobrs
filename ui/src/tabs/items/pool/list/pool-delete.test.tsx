// Item IDs are small literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  AMULET,
  ANDVARIUS,
  DOOM_LOOP,
  SOCKETED,
  poolItem,
  renderPool,
  rowButton,
} from "./pool-list-fixture";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, screen, within } from "@testing-library/react";

describe("item pool upstream row suffixes", () => {
  it("shows no suffix when active, (Used in 'X') in other sets/specs, and (Unused) otherwise", () => {
    const inOtherSet = { ...DOOM_LOOP, used_in_sets: [4] };
    const inOtherSpec = { ...ANDVARIUS, used_in_specs: [2] };
    const unused = poolItem({ base: "Heavy Belt", id: 9, name: "Plain Sash", rarity: "NORMAL" });
    renderPool({ items: [inOtherSet, inOtherSpec, AMULET, SOCKETED, unused] });

    expect(rowButton(inOtherSet.title).textContent).toBe(`${inOtherSet.title} (Used in 'Mapping')`);
    expect(rowButton(inOtherSpec.title).textContent).toBe(
      `${inOtherSpec.title} (Used in 'Bossing')`,
    );
    expect(rowButton(AMULET.title).textContent).toBe(AMULET.title);
    expect(rowButton(SOCKETED.title).textContent).toBe(SOCKETED.title);
    expect(rowButton(unused.title).textContent).toBe(`${unused.title} (Unused)`);
  });
});

describe("item pool delete actions", () => {
  it("deletes unused items immediately without confirmation", async () => {
    const { handleDeleteItems } = renderPool();
    fireEvent.click(screen.getByRole("button", { name: "Del Unused" }));
    await vi.waitFor(() => {
      expect(handleDeleteItems.mock.calls).toStrictEqual([[[1, 2, 3, 6]]]);
    });
  });

  it("opens a confirmation modal for Del All", async () => {
    const { handleDeleteItems } = renderPool();
    fireEvent.click(screen.getByRole("button", { name: "Del All" }));
    expect(handleDeleteItems).not.toHaveBeenCalled();

    const dialog = screen.getByRole("dialog", { name: "Delete All" });
    expect(dialog.textContent).toContain(
      "Are you sure you want to delete all items in this build?",
    );
    fireEvent.click(within(dialog).getByRole("button", { name: "Delete" }));
    await vi.waitFor(() => {
      expect(handleDeleteItems.mock.calls).toStrictEqual([[[1, 2, 3, 4, 5, 6]]]);
    });
  });

  it("deletes a selected unused item immediately without confirmation", async () => {
    const { handleDeleteItem } = renderPool();
    const deleteBtn = screen.getByRole<HTMLButtonElement>("button", { name: "Delete" });
    expect(deleteBtn.disabled).toBe(true);

    fireEvent.click(rowButton(DOOM_LOOP.title));
    expect(deleteBtn.disabled).toBe(false);
    fireEvent.click(deleteBtn);
    await vi.waitFor(() => {
      expect(handleDeleteItem).toHaveBeenCalledWith(DOOM_LOOP.id);
    });
  });

  it("confirms deleting a selected equipped item and respects Cancel", async () => {
    const { handleDeleteItem } = renderPool();
    fireEvent.click(rowButton(AMULET.title));
    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    const dialog = screen.getByRole("dialog", { name: "Delete Item" });
    expect(dialog.textContent).toContain("is currently equipped in Amulet.");
    fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
    expect(handleDeleteItem).not.toHaveBeenCalled();

    fireEvent.click(screen.getByRole("button", { name: "Delete" }));
    fireEvent.click(
      within(screen.getByRole("dialog", { name: "Delete Item" })).getByRole("button", {
        name: "Delete",
      }),
    );
    await vi.waitFor(() => {
      expect(handleDeleteItem.mock.calls).toStrictEqual([[AMULET.id]]);
    });
  });

  it("disables Del Unused when every item is in use, including jewels in inactive tree specs", () => {
    const inactiveJewel = poolItem({
      base: "Crimson Jewel",
      id: 7,
      isJewel: true,
      name: "Spec Two Eye",
      rarity: "RARE",
      usedInSpecs: [2],
    });
    renderPool({ items: [AMULET, SOCKETED, inactiveJewel] });
    expect(screen.getByRole<HTMLButtonElement>("button", { name: "Del Unused" }).disabled).toBe(
      true,
    );
  });
});
