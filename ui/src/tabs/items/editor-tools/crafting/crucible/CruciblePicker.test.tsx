import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import type { CrucibleNode } from "../../../../../backend/types/affixes";
import { CruciblePicker } from "./CruciblePicker";
import type { ItemCardSource } from "../../../card/computed/item-cards";
import { ItemCards } from "../../../card/computed/item-cards";
import type { ItemCraftPatch } from "../../../../../backend/types";

const ITEM_ID = 1;
const INITIAL_REVISION = 0;
const MOD = { id: "WeaponTreeAddedPhysical1", label: "Adds 2 to 6 Physical Damage - Tier: 1" };
const EMPTY_NODE: CrucibleNode = { options: [], selected: "" };
const LINE = "Adds 2 to 6 Physical Damage";
const WITH_MOD = `Rarity: RARE\nDoom Edge\nCorsair Sword\nImplicits: 0\n{crucible}${LINE}`;
const modPreviews = vi
  .fn<NonNullable<ItemCardSource["crucibleModPreviews"]>>()
  .mockResolvedValue({ slot: "Weapon 1", texts: [WITH_MOD] });

function crucibleSource(): ItemCardSource {
  return {
    cards: {},
    compareItem: vi.fn<ItemCardSource["compareItem"]>(),
    crucibleModPreviews: modPreviews,
    crucibleNodes: vi
      .fn<NonNullable<ItemCardSource["crucibleNodes"]>>()
      .mockResolvedValue([
        { options: [MOD], selected: MOD.id },
        EMPTY_NODE,
        EMPTY_NODE,
        EMPTY_NODE,
        EMPTY_NODE,
      ]),
    itemAffixPreviews: vi.fn<ItemCardSource["itemAffixPreviews"]>(),
    itemCard: vi.fn<ItemCardSource["itemCard"]>(),
    onToggleLine: vi.fn<ItemCardSource["onToggleLine"]>(),
    rankItems: vi.fn<ItemCardSource["rankItems"]>(),
    revision: INITIAL_REVISION,
  };
}

function renderPicker(): ReturnType<typeof vi.fn<(patch: ItemCraftPatch) => Promise<boolean>>> {
  const onPatch = vi.fn<(patch: ItemCraftPatch) => Promise<boolean>>().mockResolvedValue(true);
  const source = crucibleSource();
  render(
    <ItemCards.Provider value={source}>
      <CruciblePicker itemId={ITEM_ID} disabled={false} onPatch={onPatch} />
    </ItemCards.Provider>,
  );
  return onPatch;
}

function selectNone(): void {
  fireEvent.change(screen.getByLabelText("Node 1"), { target: { value: "" } });
}

describe(CruciblePicker, () => {
  it("discards a cancelled change and restores the saved modifier", async () => {
    const onPatch = renderPicker();
    const open = await screen.findByRole("button", { name: "Add Crucible mod..." });

    fireEvent.click(open);
    selectNone();
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onPatch).not.toHaveBeenCalled();
    fireEvent.click(open);
    const selected = within(screen.getByRole("dialog")).getByRole("option", { name: MOD.label });
    expect(selected).toHaveProperty("selected", true);
  });

  it("shows the item with the modifier of a hovered node", async () => {
    renderPicker();
    fireEvent.click(await screen.findByRole("button", { name: "Add Crucible mod..." }));
    fireEvent.mouseEnter(screen.getByLabelText("Node 1"));
    await expect(screen.findByText(LINE)).resolves.toBeDefined();
    expect(modPreviews).toHaveBeenCalledWith(ITEM_ID, [MOD.id]);
    fireEvent.mouseLeave(screen.getByLabelText("Node 1"));
    await vi.waitFor(() => {
      expect(screen.queryByText(LINE)).toBeNull();
    });
  });

  it("clears a saved modifier when Add succeeds", async () => {
    const onPatch = renderPicker();
    fireEvent.click(await screen.findByRole("button", { name: "Add Crucible mod..." }));
    selectNone();
    fireEvent.click(screen.getByRole("button", { name: /^Add$/u }));
    expect(onPatch).toHaveBeenCalledWith({ crucible: ["", "", "", "", ""] });
    await vi.waitFor(() => {
      expect(screen.queryByRole("dialog")).toBeNull();
    });
  });
});
