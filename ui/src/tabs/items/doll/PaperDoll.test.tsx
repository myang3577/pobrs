// Counts of rendered slots read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemView } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { Mock } from "vitest";
import { PaperDoll } from "./PaperDoll";
import { parseMockItemCraftState } from "../../../backend/mock-build/item-controls";
import { slotsForGame } from "../../../header/game-metadata";

function item(slot: string, rarity: string, title: string): Omit<ItemView, "id"> {
  const raw = `Rarity: ${rarity}\n${title}\nSteel Ring`;
  return { active: true, craft_state: parseMockItemCraftState("poe1", raw), raw, slot, title };
}

function withIds(items: readonly Omit<ItemView, "id">[]): readonly ItemView[] {
  return items.map((entry, idx) => ({ ...entry, id: idx + 1 }));
}

const POE1_ITEMS = withIds([
  item("Weapon 1", "UNIQUE", "Death's Hand"),
  item("Helmet", "RARE", "Doom Crown"),
  item("Ring 1", "MAGIC", "Sapphire Ring of the Whale"),
  item("Boots", "NORMAL", "Iron Greaves"),
  item("Flask 1", "MAGIC", "Divine Life Flask"),
  item("Body", "UNIQUE", "Uulgraft"),
  item("Weapon 1 Swap", "RARE", "Swap Axe"),
]);

const POE2_ITEMS = withIds([
  item("Weapon 1", "UNIQUE", "Quarterstaff"),
  item("Ring 3", "RARE", "Third Band"),
  item("Flask 1", "MAGIC", "Ultimate Life Flask"),
  item("Charm 1", "MAGIC", "Thawing Charm"),
  item("Weapon 2 Swap", "RARE", "Swap Focus"),
]);

const OLD_TREE_SLOTS = slotsForGame("poe1").filter(
  (slot) => !["Ring 3", "Graft 1", "Graft 2", "Head", "Body", "Arm", "Leg"].includes(slot),
);

interface DollOptions {
  readonly game?: Game;
  readonly items?: readonly ItemView[];
  readonly slots?: readonly string[];
  readonly selectedSlot?: string;
  readonly weaponSet?: number;
  readonly weaponSetCount?: number;
  readonly onToggleFlask?: (slot: string) => Promise<boolean>;
}

const POE2_INACTIVE_CHARM = withIds([
  item("Flask 1", "MAGIC", "Ultimate Life Flask"),
  { ...item("Charm 1", "MAGIC", "Thawing Charm"), active: false },
]);

function renderDoll(options: DollOptions): Mock<(slot: string) => void> {
  const onSelect = vi.fn<(slot: string) => void>();
  render(
    <PaperDoll
      game={options.game ?? "poe1"}
      slots={options.slots ?? OLD_TREE_SLOTS}
      items={options.items ?? POE1_ITEMS}
      selectedSlot={options.selectedSlot ?? ""}
      weaponSet={options.weaponSet ?? 1}
      weaponSetCount={options.weaponSetCount ?? 2}
      onSelect={onSelect}
      onToggleFlask={options.onToggleFlask ?? vi.fn<(slot: string) => Promise<boolean>>()}
    />,
  );
  return onSelect;
}

function checkboxLabelsIn(groupName: string): readonly string[] {
  const group = screen.getByRole("group", { name: groupName });
  return within(group)
    .queryAllByRole("checkbox")
    .map((box) => box.getAttribute("aria-label") ?? "");
}

function buttonLabelsIn(groupName: string): readonly string[] {
  const group = screen.getByRole("group", { name: groupName });
  return within(group)
    .getAllByRole("button")
    .map((button) => button.getAttribute("aria-label") ?? "");
}

describe(PaperDoll, () => {
  it.each([
    [/^Weapon 1: /u, "item-card-unique"],
    [/^Helmet: /u, "item-card-rare"],
    [/^Ring 1: /u, "item-card-magic"],
    [/^Boots: /u, "item-card-normal"],
  ] as const)("colors the slot %s by item rarity", (name, className) => {
    renderDoll({});
    expect(screen.getByRole("button", { name }).className).toContain(className);
  });

  it("renders PoE 1 with 5 flasks and no slots that the build cannot use", () => {
    renderDoll({ game: "poe1" });
    const grid = screen.getByRole("group", { name: "Equipment" });
    expect(within(grid).queryByText("Ring 3")).toBeNull();
    expect(within(grid).queryByText("Charm 1")).toBeNull();
    expect(buttonLabelsIn("Flasks")).toStrictEqual([
      "Flask 1: Divine Life Flask",
      "Flask 2: empty",
      "Flask 3: empty",
      "Flask 4: empty",
      "Flask 5: empty",
    ]);
    expect(screen.queryByRole("group", { name: "Other slots" })).toBeNull();
  });

  it("shows empty and filled slots that only some PoE 1 builds can use", () => {
    renderDoll({ slots: [...OLD_TREE_SLOTS, "Head", "Body", "Arm", "Leg"] });
    expect(buttonLabelsIn("Other slots")).toStrictEqual([
      "Head: empty",
      "Body: Uulgraft",
      "Arm: empty",
      "Leg: empty",
    ]);
  });

  it("renders PoE 2 with Ring 3, limbs, Prospero's Coins, 2 flasks, and 3 charms", () => {
    const slots = slotsForGame("poe2");
    renderDoll({ game: "poe2", items: POE2_ITEMS, slots });
    expect(buttonLabelsIn("Other slots")).toStrictEqual([
      "Arm 1: empty",
      "Arm 2: empty",
      "Leg 1: empty",
      "Leg 2: empty",
      "Prospero's Coin 1: empty",
      "Prospero's Coin 2: empty",
    ]);
    const grid = screen.getByRole("group", { name: "Equipment" });
    const ring3 = within(grid).getByRole("button", { name: "Ring 3: Third Band" });
    expect([ring3.style.gridColumn, ring3.style.gridRow]).toStrictEqual(["4", "2"]);
    expect(buttonLabelsIn("Flasks and charms")).toStrictEqual([
      "Flask 1: Ultimate Life Flask",
      "Flask 2: empty",
      "Charm 1: Thawing Charm",
      "Charm 2: empty",
      "Charm 3: empty",
    ]);
  });

  it("shows swap weapons in the weapon swap strip while weapon set I is active", () => {
    const onSelect = renderDoll({ game: "poe1", weaponSet: 1 });
    expect(buttonLabelsIn("Weapon swap")).toStrictEqual([
      "Weapon 1 Swap: Swap Axe",
      "Weapon 2 Swap: empty",
    ]);
    fireEvent.click(screen.getByRole("button", { name: "Weapon 2 Swap: empty" }));
    expect(onSelect).toHaveBeenCalledWith("Weapon 2 Swap");
  });

  it("swaps weapon cells in the grid and moves primary weapons to the swap strip on set II", () => {
    renderDoll({ game: "poe1", weaponSet: 2 });
    const grid = screen.getByRole("group", { name: "Equipment" });
    const swap = within(grid).getByRole("button", { name: "Weapon 1 Swap: Swap Axe" });
    const empty = within(grid).getByRole("button", { name: "Weapon 2 Swap: empty" });
    expect([swap, empty].map((cell) => [cell.style.gridColumn, cell.style.gridRow])).toStrictEqual([
      ["1", "1"],
      ["4", "1"],
    ]);
    expect(buttonLabelsIn("Weapon swap")).toStrictEqual([
      "Weapon 1: Death's Hand",
      "Weapon 2: empty",
    ]);
  });

  it("shows set 3 weapons in the main grid and sets I and II in the swap strip on set III", () => {
    renderDoll({
      game: "poe2",
      items: withIds([
        item("Weapon 1", "UNIQUE", "Death's Hand"),
        item("Weapon 1 Swap", "RARE", "Swap Axe"),
        item("Weapon 1 Set 3", "RARE", "Third Bow"),
      ]),
      weaponSet: 3,
      weaponSetCount: 3,
    });
    const grid = screen.getByRole("group", { name: "Equipment" });
    expect(within(grid).getByRole("button", { name: "Weapon 1 Set 3: Third Bow" })).toBeDefined();
    expect(within(grid).getByRole("button", { name: "Weapon 2 Set 3: empty" })).toBeDefined();
    expect(buttonLabelsIn("Weapon swap")).toStrictEqual([
      "Weapon 1: Death's Hand",
      "Weapon 2: empty",
      "Weapon 1 Swap: Swap Axe",
      "Weapon 2 Swap: empty",
    ]);
  });

  it("selects empty and equipped slots on click", () => {
    const onSelect = renderDoll({ selectedSlot: "Helmet" });
    expect(screen.getByRole("button", { name: /^Helmet: /u }).getAttribute("aria-pressed")).toBe(
      "true",
    );
    const amulet = screen.getByRole("button", { name: "Amulet: empty" });
    expect(amulet.getAttribute("aria-pressed")).toBe("false");
    fireEvent.click(amulet);
    fireEvent.click(screen.getByRole("button", { name: /^Boots: /u }));
    expect(onSelect.mock.calls).toStrictEqual([["Amulet"], ["Boots"]]);
  });

  it("shows the item card on hover and hides it on leave", () => {
    renderDoll({});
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
    renderDoll({});
    const weapon = screen.getByRole("button", { name: /^Weapon 1: /u });
    fireEvent.focus(weapon);
    expect(within(screen.getByRole("tooltip")).getByText("Death's Hand")).toBeDefined();
    fireEvent.blur(weapon);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});

describe("paper doll flask and charm toggles", () => {
  it("shows active checkboxes on equipped PoE 1 flasks and no other slots", () => {
    renderDoll({ game: "poe1" });
    expect(checkboxLabelsIn("Flasks")).toStrictEqual(["Activate Flask 1"]);
    expect(checkboxLabelsIn("Equipment")).toStrictEqual(["Activate Flask 1"]);
  });

  it("shows active checkboxes on equipped PoE 2 flasks and charms", () => {
    renderDoll({ game: "poe2", items: POE2_ITEMS });
    expect(checkboxLabelsIn("Flasks and charms")).toStrictEqual([
      "Activate Flask 1",
      "Activate Charm 1",
    ]);
  });

  it("toggles a flask from its checkbox without selecting the slot", () => {
    const onToggleFlask = vi.fn<(slot: string) => Promise<boolean>>().mockResolvedValue(true);
    const onSelect = renderDoll({ onToggleFlask });
    const toggle = screen.getByRole<HTMLInputElement>("checkbox", { name: "Activate Flask 1" });
    expect(toggle.checked).toBe(true);
    fireEvent.click(toggle);
    expect(onToggleFlask).toHaveBeenCalledWith("Flask 1");
    expect(onSelect).not.toHaveBeenCalled();
  });

  it("dims inactive flasks and charms and keeps active ones bright", () => {
    renderDoll({ game: "poe2", items: POE2_INACTIVE_CHARM });
    const charm = screen.getByRole("button", { name: "Charm 1: Thawing Charm" });
    const flask = screen.getByRole("button", { name: "Flask 1: Ultimate Life Flask" });
    expect(charm.className).toContain("doll-slot-inactive");
    expect(flask.className).not.toContain("doll-slot-inactive");
    expect(
      screen.getByRole<HTMLInputElement>("checkbox", { name: "Activate Charm 1" }).checked,
    ).toBe(false);
  });
});
