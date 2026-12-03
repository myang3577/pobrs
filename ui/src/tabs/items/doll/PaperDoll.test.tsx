// Counts of rendered slots read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { ItemView } from "../../../backend/types";
import { PaperDoll } from "./PaperDoll";

function item(slot: string, rarity: string, title: string): ItemView {
  return { active: true, raw: `Rarity: ${rarity}\n${title}\nSteel Ring`, slot, title };
}

const ITEMS: readonly ItemView[] = [
  item("Weapon 1", "UNIQUE", "Death's Hand"),
  item("Helmet", "RARE", "Doom Crown"),
  item("Ring 1", "MAGIC", "Sapphire Ring of the Whale"),
  item("Boots", "NORMAL", "Iron Greaves"),
  item("Flask 1", "MAGIC", "Divine Life Flask"),
  item("Graft 1", "UNIQUE", "Uulgraft"),
  item("Weapon 1 Swap", "RARE", "Swap Axe"),
];

function renderDoll(
  selected: ItemView | undefined,
  useSecondWeaponSet: boolean,
): (slot: string) => void {
  const onSelect = vi.fn<(slot: string) => void>();
  render(
    <PaperDoll
      items={ITEMS}
      selected={selected}
      useSecondWeaponSet={useSecondWeaponSet}
      onSelect={onSelect}
    />,
  );
  return onSelect;
}

describe(PaperDoll, () => {
  it.each([
    [/^Weapon 1: /u, "item-card-unique"],
    [/^Helmet: /u, "item-card-rare"],
    [/^Ring 1: /u, "item-card-magic"],
    [/^Boots: /u, "item-card-normal"],
  ] as const)("colors the slot %s by item rarity", (name, className) => {
    renderDoll(undefined, false);
    expect(screen.getByRole("button", { name }).className).toContain(className);
  });

  it("shows empty core slots as dashed buttons", () => {
    renderDoll(undefined, false);
    const grid = screen.getByRole("group", { name: "Equipment" });
    for (const slot of ["Amulet", "Weapon 2", "Ring 2", "Body Armour", "Gloves", "Belt"]) {
      expect(within(grid).getByText(slot).parentElement?.className).toContain("doll-slot-empty");
    }
  });

  it("groups flasks and other slots", () => {
    renderDoll(undefined, false);
    const flasks = screen.getByRole("group", { name: "Flasks and charms" });
    expect(within(flasks).getAllByRole("button")).toHaveLength(1);
    const others = screen.getByRole("group", { name: "Other slots" });
    expect(within(others).getByRole("button", { name: "Graft 1: Uulgraft" })).toBeDefined();
  });

  it("hides the swap weapons while weapon set I is active", () => {
    renderDoll(undefined, false);
    expect(screen.queryByRole("group", { name: "Swap weapons" })).toBeNull();
  });

  it("shows the swap weapons in the weapon cells while weapon set II is active", () => {
    renderDoll(undefined, true);
    const grid = screen.getByRole("group", { name: "Equipment" });
    const swap = within(grid).getByRole("button", { name: "Weapon 1 Swap: Swap Axe" });
    const empty = within(grid).getByRole("button", { name: "Weapon 2 Swap: empty" });
    expect([swap, empty].map((cell) => [cell.style.gridColumn, cell.style.gridRow])).toStrictEqual([
      ["1", "1"],
      ["4", "1"],
    ]);
    expect(screen.queryByRole("group", { name: "Swap weapons" })).toBeNull();
  });

  it("selects an empty slot on click", () => {
    const onSelect = renderDoll(undefined, false);
    fireEvent.click(screen.getByRole("button", { name: "Amulet: empty" }));
    expect(onSelect).toHaveBeenCalledWith("Amulet");
  });

  it("selects a slot on click and marks the selected slot", () => {
    const onSelect = renderDoll(ITEMS[1], false);
    expect(screen.getByRole("button", { name: /^Helmet: /u }).getAttribute("aria-pressed")).toBe(
      "true",
    );
    fireEvent.click(screen.getByRole("button", { name: /^Boots: /u }));
    expect(onSelect).toHaveBeenCalledWith("Boots");
  });

  it("shows the item card on hover and hides it on leave", () => {
    renderDoll(undefined, false);
    const helmet = screen.getByRole("button", { name: /^Helmet: /u });
    expect(screen.queryByRole("tooltip")).toBeNull();
    fireEvent.mouseEnter(helmet);
    const card = within(screen.getByRole("tooltip")).getByLabelText("Item tooltip");
    expect(card.className).toContain("item-card-rare");
    expect(within(card).getByText("Doom Crown")).toBeDefined();
    fireEvent.mouseLeave(helmet);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });

  it("shows the item card on keyboard focus and hides it on blur", () => {
    renderDoll(undefined, false);
    const weapon = screen.getByRole("button", { name: /^Weapon 1: /u });
    fireEvent.focus(weapon);
    expect(within(screen.getByRole("tooltip")).getByText("Death's Hand")).toBeDefined();
    fireEvent.blur(weapon);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
