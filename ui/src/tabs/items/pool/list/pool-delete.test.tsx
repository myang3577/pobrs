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

    expect(rowButton(inOtherSet.name).textContent).toBe(`${inOtherSet.name} (Used in 'Mapping')`);
    expect(rowButton(inOtherSpec.name).textContent).toBe(`${inOtherSpec.name} (Used in 'Bossing')`);
    expect(rowButton(AMULET.name).textContent).toBe(AMULET.name);
    expect(rowButton(SOCKETED.name).textContent).toBe(SOCKETED.name);
    expect(rowButton(unused.name).textContent).toBe(`${unused.name} (Unused)`);
  });

  it("shows the upstream item name: the name line of a magic item, title and base of a rare", () => {
    const flask = poolItem({
      base: "Unique ID: dec0cb2a5a5f",
      id: 9,
      name: "Alchemist's Basalt Flask of the Dove",
      rarity: "MAGIC",
    });
    renderPool({ items: [flask, DOOM_LOOP] });
    expect(
      screen
        .getAllByRole("button")
        .map((button) => button.textContent)
        .filter((text) => text.endsWith("(Unused)")),
    ).toStrictEqual([
      "Alchemist's Basalt Flask of the Dove (Unused)",
      "Doom Loop, Iron Ring (Unused)",
    ]);
  });
});

/** Selects an item, opens its delete confirmation, reads the text, and cancels it. */
function confirmText(name: string): string | null {
  fireEvent.click(rowButton(name));
  fireEvent.click(screen.getByRole("button", { name: "Delete" }));
  const dialog = screen.getByRole("dialog", { name: "Delete Item" });
  const text = dialog.textContent;
  fireEvent.click(within(dialog).getByRole("button", { name: "Cancel" }));
  return text;
}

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

    fireEvent.click(rowButton(DOOM_LOOP.name));
    expect(deleteBtn.disabled).toBe(false);
    fireEvent.click(deleteBtn);
    await vi.waitFor(() => {
      expect(handleDeleteItem).toHaveBeenCalledWith(DOOM_LOOP.id);
    });
  });

  it("confirms deleting a selected equipped item and respects Cancel", async () => {
    const { handleDeleteItem } = renderPool();
    fireEvent.click(rowButton(AMULET.name));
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

  it("names the first equipped slot, its item set, and the tree socket in the confirmation", () => {
    const inOtherSet = poolItem({
      base: "Iron Ring",
      firstEquipped: { item_set: 4, label: "Ring 1" },
      id: 1,
      name: "Doom Loop",
      rarity: "RARE",
      usedInSets: [4],
    });
    renderPool({ items: [inOtherSet, SOCKETED] });
    expect(confirmText(inOtherSet.name)).toContain(
      "Doom Loop, Iron Ring is currently equipped in Ring 1 in set 'Mapping'.",
    );
    expect(confirmText(SOCKETED.name)).toContain(
      "Grim Eye, Cobalt Jewel is currently equipped in Socket.",
    );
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
