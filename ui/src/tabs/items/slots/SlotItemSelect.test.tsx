// Item IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Test fixtures mirror Rust Option<T> null payloads.
/* oxlint-disable unicorn/no-null */

import type { BuildItemView, ItemView } from "../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import {
  parseMockItemControls,
  parseMockItemCraftState,
} from "../../../backend/mock-build/item-controls";
import type { Mock } from "vitest";
import { SlotItemSelect } from "./SlotItemSelect";

function ring(id: number, name: string, equippedSlot: string | null): BuildItemView {
  const raw = `Rarity: RARE\n${name}\nIron Ring`;
  return {
    compatible_slots: ["Ring 1", "Ring 2"],
    controls: parseMockItemControls("poe1", raw),
    craft_state: parseMockItemCraftState("poe1", raw),
    equipped_slot: equippedSlot,
    first_equipped: null,
    id,
    is_jewel: false,
    name: `${name}, Iron Ring`,
    raw,
    title: name,
    used_in_sets: [],
  };
}

function worn(item: BuildItemView, slot: string): ItemView {
  const { craft_state, id, raw, title } = item;
  return { active: true, craft_state, id, raw, slot, title };
}

// oxlint-disable-next-line unicorn/no-null -- An item without a slot has a null slot.
const FREE = ring(1, "Free Loop", null);
const WORN = ring(2, "Worn Loop", "Ring 1");
const BELT: BuildItemView = { ...FREE, compatible_slots: ["Belt"], id: 3, title: "Cord" };
const ITEMS = [FREE, WORN, BELT];
const NONE_SOCKETED: ReadonlySet<number> = new Set();

interface Handlers {
  readonly onEquip: Mock<(itemId: number, slot: string) => Promise<boolean>>;
  readonly onOpenItem: Mock<(itemId: number) => void>;
  readonly onUnequip: Mock<(slot: string) => Promise<boolean>>;
}

function renderSelect(slot: string, item?: ItemView): Handlers {
  const handleEquip = vi
    .fn<(itemId: number, slot: string) => Promise<boolean>>()
    .mockResolvedValue(true);
  const handleOpen = vi.fn<(itemId: number) => void>();
  const handleUnequip = vi.fn<(slot: string) => Promise<boolean>>().mockResolvedValue(true);
  render(
    <SlotItemSelect
      slot={slot}
      label={slot}
      allItems={ITEMS}
      socketedIds={NONE_SOCKETED}
      item={item}
      onEquip={handleEquip}
      onOpenItem={handleOpen}
      onUnequip={handleUnequip}
    />,
  );
  return { onEquip: handleEquip, onOpenItem: handleOpen, onUnequip: handleUnequip };
}

function optionLabels(select: HTMLElement): readonly (string | null)[] {
  return within(select)
    .getAllByRole("option")
    .map((option) => option.textContent);
}

describe(SlotItemSelect, () => {
  it("labels the slot and lists None and the items that fit, marking items worn elsewhere", () => {
    renderSelect("Ring 2");
    expect(screen.getByText("Ring 2:")).toBeDefined();
    const select = screen.getByRole<HTMLSelectElement>("combobox", { name: "Item in Ring 2" });
    expect(optionLabels(select)).toStrictEqual(["None", "Free Loop", "Worn Loop (equipped)"]);
    expect(select.value).toBe("");
  });

  it("equips the chosen item and empties the slot with None", () => {
    const { onEquip, onUnequip } = renderSelect("Ring 1", worn(WORN, "Ring 1"));
    const select = screen.getByRole<HTMLSelectElement>("combobox", { name: "Item in Ring 1" });
    expect(select.value).toBe("2");
    expect(optionLabels(select)).toStrictEqual(["None", "Free Loop", "Worn Loop"]);
    fireEvent.change(select, { target: { value: "1" } });
    fireEvent.change(select, { target: { value: "" } });
    expect(onEquip).toHaveBeenCalledWith(FREE.id, "Ring 1");
    expect(onUnequip).toHaveBeenCalledWith("Ring 1");
  });

  it("opens its item with E only while the mouse is over the slot", () => {
    const { onOpenItem } = renderSelect("Ring 1", worn(WORN, "Ring 1"));
    fireEvent.keyDown(document, { key: "e" });
    expect(onOpenItem).not.toHaveBeenCalled();
    const select = screen.getByRole("combobox", { name: "Item in Ring 1" });
    fireEvent.mouseEnter(select);
    fireEvent.keyDown(document, { ctrlKey: true, key: "e" });
    fireEvent.keyDown(document, { key: "e" });
    expect(onOpenItem).toHaveBeenCalledExactlyOnceWith(WORN.id);
  });

  it("is disabled when no item fits the slot", () => {
    renderSelect("Amulet");
    const select = screen.getByRole<HTMLSelectElement>("combobox", { name: "Item in Amulet" });
    expect(select.disabled).toBe(true);
    expect(optionLabels(select)).toStrictEqual(["None"]);
  });

  it("shows the item card on hover and hides it on leave", () => {
    renderSelect("Ring 1", worn(WORN, "Ring 1"));
    const select = screen.getByRole("combobox", { name: "Item in Ring 1" });
    fireEvent.mouseEnter(select);
    expect(within(screen.getByRole("tooltip")).getByText("Worn Loop")).toBeDefined();
    fireEvent.mouseLeave(select);
    expect(screen.queryByRole("tooltip")).toBeNull();
  });
});
