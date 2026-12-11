// Item IDs read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import {
  parseMockItemControls,
  parseMockItemCraftState,
} from "../../../../backend/mock-build/item-controls";
import type { BuildItemView } from "../../../../backend/types";
import { SlotItemSelect } from "./SlotItemSelect";

function ring(id: number, name: string, worn: string | null): BuildItemView {
  const raw = `Rarity: RARE\n${name}\nIron Ring`;
  return {
    compatible_slots: ["Ring 1", "Ring 2"],
    controls: parseMockItemControls("poe1", raw),
    craft_state: parseMockItemCraftState("poe1", raw),
    equipped_slot: worn,
    id,
    is_jewel: false,
    raw,
    title: name,
    used_in_sets: [],
  };
}

// oxlint-disable-next-line unicorn/no-null -- An item without a slot has a null slot.
const FREE = ring(1, "Free Loop", null);
const WORN = ring(2, "Worn Loop", "Ring 1");
const BELT: BuildItemView = { ...FREE, compatible_slots: ["Belt"], id: 3, title: "Cord" };
const ITEMS = [FREE, WORN, BELT];

function renderSelect(
  slot: string,
  itemId?: number,
): {
  readonly onEquip: ReturnType<typeof vi.fn>;
  readonly onUnequip: ReturnType<typeof vi.fn>;
} {
  const onEquip = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  const onUnequip = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  render(
    <SlotItemSelect
      game="poe1"
      slot={slot}
      allItems={ITEMS}
      itemId={itemId}
      onEquip={onEquip}
      onUnequip={onUnequip}
    />,
  );
  return { onEquip, onUnequip };
}

describe(SlotItemSelect, () => {
  it("lists the items that fit the slot and tells where one is worn", () => {
    renderSelect("Ring 2");
    const select = screen.getByRole<HTMLSelectElement>("combobox", { name: "Item in Ring 2" });
    const labels = within(select)
      .getAllByRole("option")
      .map((option) => option.textContent);
    expect(labels).toStrictEqual(["None", "Free Loop", "Worn Loop (in Ring 1)"]);
    expect(select.value).toBe("");
  });

  it("equips the chosen item, and empties the slot with None", () => {
    const { onEquip, onUnequip } = renderSelect("Ring 1", WORN.id);
    const select = screen.getByRole<HTMLSelectElement>("combobox", { name: "Item in Ring 1" });
    expect(select.value).toBe("2");
    fireEvent.change(select, { target: { value: "1" } });
    fireEvent.change(select, { target: { value: "" } });
    expect(onEquip).toHaveBeenCalledWith(FREE.id, "Ring 1");
    expect(onUnequip).toHaveBeenCalledWith("Ring 1");
  });
});
