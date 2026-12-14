// Item IDs and weapon set numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { BuildView, Game, ItemView } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import { EquipmentList } from "./EquipmentList";
import { demoBuild } from "../../../backend/mock-demo";
import { parseMockItemCraftState } from "../../../backend/mock-build/item-controls";
import { slotsForGame } from "../../../header/game-metadata";

type Edits = Parameters<typeof EquipmentList>[0]["edits"];

const OPTIONAL_POE1_SLOTS = new Set(["Ring 3", "Graft 1", "Graft 2", "Head", "Body", "Arm", "Leg"]);
const BASIC_POE1_SLOTS = slotsForGame("poe1").filter((slot) => !OPTIONAL_POE1_SLOTS.has(slot));
const NO_NOTE: Awaited<ReturnType<Edits["readBuildPlannerNote"]>> = {
  generated_text: "",
  note: "",
};

function worn(slot: string, title: string, active = true): ItemView {
  const raw = `Rarity: MAGIC\n${title}\nDivine Life Flask`;
  return { active, craft_state: parseMockItemCraftState("poe1", raw), id: 1, raw, slot, title };
}

interface ListOptions {
  readonly game?: Game;
  readonly slots?: readonly string[];
  readonly items?: readonly ItemView[];
  readonly weaponSet?: number;
  readonly weaponSetCount?: number;
}

function edits(): Edits {
  return {
    handleEquipCustomItem: vi.fn<Edits["handleEquipCustomItem"]>().mockResolvedValue(true),
    handleEquipPoolItem: vi.fn<Edits["handleEquipPoolItem"]>().mockResolvedValue(true),
    handleSetBuildPlannerNote: vi.fn<Edits["handleSetBuildPlannerNote"]>().mockResolvedValue(true),
    handleSetWeaponSet: vi.fn<Edits["handleSetWeaponSet"]>().mockResolvedValue(true),
    handleToggleFlask: vi.fn<Edits["handleToggleFlask"]>().mockResolvedValue(true),
    handleUnequipSlot: vi.fn<Edits["handleUnequipSlot"]>().mockResolvedValue(true),
    readBuildPlannerNote: vi.fn<Edits["readBuildPlannerNote"]>().mockResolvedValue(NO_NOTE),
  };
}

function buildOf(options: ListOptions): BuildView {
  return {
    ...demoBuild(options.game ?? "poe1", false),
    character_runes: [],
    equipment_slots: options.slots ?? BASIC_POE1_SLOTS,
    items: options.items ?? [],
    jewel_sockets: [],
    weapon_set: options.weaponSet ?? 1,
    weapon_set_count: options.weaponSetCount ?? 2,
  };
}

function renderList(options: ListOptions = {}): Edits {
  const build = buildOf(options);
  const handlers = edits();
  render(
    <EquipmentList
      game={build.game}
      build={build}
      slots={build.equipment_slots ?? BASIC_POE1_SLOTS}
      edits={handlers}
      onOpenItem={vi.fn<(itemId: number) => void>()}
    />,
  );
  return handlers;
}

function slotSelects(): readonly string[] {
  return screen
    .getAllByRole("combobox")
    .map((select) => (select.getAttribute("aria-label") ?? "").replace("Item in ", ""));
}

function labelOf(slot: string): string | null | undefined {
  const select = screen.getByRole("combobox", { name: `Item in ${slot}` });
  return select.closest(".slot-select-row")?.querySelector("label")?.textContent;
}

function checkbox(name: string): HTMLInputElement {
  return screen.getByRole<HTMLInputElement>("checkbox", { name });
}

const POE2_ITEMS = [worn("Charm 1", "Thawing Charm", false)];
const POE2_SLOTS = [...slotsForGame("poe2"), "Ring 1 Jewel Socket 1"];

describe(EquipmentList, () => {
  it("lists the PoE 1 slots of weapon set I in upstream order under the header", () => {
    renderList();
    expect(screen.getByText("Equipped items:")).toBeDefined();
    expect(slotSelects()).toStrictEqual([
      "Weapon 1",
      "Weapon 2",
      "Helmet",
      "Body Armour",
      "Gloves",
      "Boots",
      "Amulet",
      "Ring 1",
      "Ring 2",
      "Belt",
      "Flask 1",
      "Flask 2",
      "Flask 3",
      "Flask 4",
      "Flask 5",
    ]);
  });

  it("puts grafts before the flasks and Wickerman slots last under their header", () => {
    renderList({ slots: slotsForGame("poe1").filter((slot) => slot !== "Ring 3") });
    const order = slotSelects();
    expect(order.slice(order.indexOf("Belt"), order.indexOf("Flask 1") + 1)).toStrictEqual([
      "Belt",
      "Graft 1",
      "Graft 2",
      "Flask 1",
    ]);
    expect(order.slice(-4)).toStrictEqual(["Head", "Body", "Arm", "Leg"]);
    const header = screen.getByText("Wickerman:");
    expect(header.nextElementSibling?.contains(screen.getByLabelText("Item in Head"))).toBe(true);
  });

  it("shows only the active weapon set in place, labelled like the first set", () => {
    renderList({ weaponSet: 2 });
    expect(slotSelects().slice(0, 2)).toStrictEqual(["Weapon 1 Swap", "Weapon 2 Swap"]);
    expect(labelOf("Weapon 1 Swap")).toBe("Weapon 1:");
  });

  it("switches the weapon set with the I and II buttons", () => {
    const handlers = renderList();
    expect(screen.getByRole("group", { name: "Weapon Set" }).textContent).toBe("Weapon Set:III");
    fireEvent.click(screen.getByRole("button", { name: "Weapon Set II" }));
    expect(handlers.handleSetWeaponSet).toHaveBeenCalledWith(2);
  });

  it("lists the abyssal sockets of an item under its slot", () => {
    renderList({ slots: [...BASIC_POE1_SLOTS, "Belt Abyssal Socket 1", "Belt Abyssal Socket 2"] });
    const order = slotSelects();
    expect(order.slice(order.indexOf("Belt"), order.indexOf("Belt") + 4)).toStrictEqual([
      "Belt",
      "Belt Abyssal Socket 1",
      "Belt Abyssal Socket 2",
      "Flask 1",
    ]);
    expect(labelOf("Belt Abyssal Socket 2")).toBe("Abyssal #2:");
  });

  it("has a check box left of each flask, disabled when the slot is empty", () => {
    renderList({ items: [worn("Flask 1", "Divine Life Flask")] });
    const boxes = screen.getAllByRole<HTMLInputElement>("checkbox");
    expect(boxes.map((box) => [box.getAttribute("aria-label"), box.disabled])).toStrictEqual([
      ["Activate Flask 1", false],
      ["Activate Flask 2", true],
      ["Activate Flask 3", true],
      ["Activate Flask 4", true],
      ["Activate Flask 5", true],
    ]);
    expect(checkbox("Activate Flask 1").parentElement?.title).toBe("Activate this flask.");
  });

  it("toggles the flask from its check box", () => {
    const handlers = renderList({ items: [worn("Flask 1", "Divine Life Flask")] });
    expect(checkbox("Activate Flask 1").checked).toBe(true);
    fireEvent.click(checkbox("Activate Flask 1"));
    expect(handlers.handleToggleFlask).toHaveBeenCalledWith("Flask 1");
  });

  it("lists PoE 2 charms before flasks, and jewel sockets under their ring", () => {
    renderList({ game: "poe2", items: POE2_ITEMS, slots: POE2_SLOTS, weaponSetCount: 3 });
    const order = slotSelects();
    expect(order.slice(order.indexOf("Belt"))).toStrictEqual([
      "Belt",
      "Charm 1",
      "Charm 2",
      "Charm 3",
      "Flask 1",
      "Flask 2",
      "Arm 1",
      "Arm 2",
      "Leg 1",
      "Leg 2",
      "Prospero's Coin 1",
      "Prospero's Coin 2",
    ]);
    expect(order[order.indexOf("Ring 1") + 1]).toBe("Ring 1 Jewel Socket 1");
    expect(labelOf("Ring 1 Jewel Socket 1")).toBe("Jewel #1:");
  });

  it("has PoE 2 charm check boxes, note buttons, and weapon set III", () => {
    renderList({ game: "poe2", items: POE2_ITEMS, slots: POE2_SLOTS, weaponSetCount: 3 });
    const charm = checkbox("Activate Charm 1");
    expect([charm.checked, charm.disabled, charm.parentElement?.title]).toStrictEqual([
      false,
      false,
      "Activate this charm.",
    ]);
    expect(screen.getByRole("button", { name: "Build planner note of Weapon 1" })).toBeDefined();
    expect(screen.queryByRole("button", { name: "Build planner note of Arm 1" })).toBeNull();
    expect(screen.getByRole("button", { name: "Weapon Set III" })).toBeDefined();
  });

  it("has no note buttons in PoE 1", () => {
    renderList();
    expect(screen.queryByRole("button", { name: /^Build planner note/u })).toBeNull();
  });
});
