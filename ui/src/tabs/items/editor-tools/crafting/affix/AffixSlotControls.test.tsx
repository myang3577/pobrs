// Test fixtures mirror Rust Option<T> null payloads and IPC numbers; the mock pools answer at once.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null, typescript/require-await */

// Each test renders once.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import { ARMOUR, LIFE, STRENGTH, ringPool } from "./affix-slot-fixture";
import type { AffixQuery, ItemAffixPool, ItemCraftState } from "../../../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import { AffixSlotControls } from "./AffixSlotControls";
import { parseMockItemCraftState } from "../../../../../backend/mock-build/item-controls";

const RAW = "Rarity: MAGIC\nSteel Ring\nCrafted: true\nPrefix: {range:0.5}Life9\nSuffix: None";

type SetSlot = (itemId: number, patch: unknown) => Promise<boolean>;

function renderSlots(craft: Partial<ItemCraftState> = {}): ReturnType<typeof vi.fn<SetSlot>> {
  const onSetAffixSlot = vi.fn<SetSlot>().mockResolvedValue(true);
  const pools = vi
    .fn<(itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>>()
    .mockImplementation(async (_itemId, query) =>
      ringPool([LIFE, ARMOUR, STRENGTH].filter((group) => group.affix_type === query?.affix_type)),
    );
  const craftState = { ...parseMockItemCraftState("poe1", RAW), ...craft };
  render(
    <AffixSlotControls
      game="poe1"
      itemId={7}
      buildRevision={1}
      craftState={craftState}
      disabled={false}
      availableItemAffixes={pools}
      onSetAffixSlot={onSetAffixSlot}
    />,
  );
  return onSetAffixSlot;
}

describe(AffixSlotControls, () => {
  it("shows Modifier sorting: and one Prefix: and Suffix: drop-down for a magic item", async () => {
    renderSlots();
    expect(screen.getByText("Modifier sorting:")).toBeDefined();
    const prefix = await screen.findByLabelText<HTMLSelectElement>("Prefix 1");
    await vi.waitFor(() => {
      expect(prefix.value).toBe("explicit:IncreasedLife");
    });
    expect(
      within(prefix)
        .getAllByRole("option")
        .map((option) => option.textContent),
    ).toStrictEqual(["None", "+# to maximum Life", "+(130-160) to Armour"]);
    const suffix = screen.getByLabelText<HTMLSelectElement>("Suffix 1");
    expect(suffix.value).toBe("");
    expect(screen.queryByLabelText("Suffix 1 roll")).toBeNull();
  });

  it("sets the affix at the slider position and the tier and roll of the slider", async () => {
    const onSetAffixSlot = renderSlots();
    const roll = await screen.findByLabelText<HTMLInputElement>("Prefix 1 roll");
    await vi.waitFor(() => {
      expect(roll.value).toBe("750");
    });

    fireEvent.change(roll, { target: { value: "250" } });
    fireEvent.pointerUp(roll);
    expect(onSetAffixSlot).toHaveBeenLastCalledWith(7, { affix_id: "Life8", range: 0.5, slot: 0 });

    fireEvent.change(screen.getByLabelText("Suffix 1"), { target: { value: "explicit:Strength" } });
    expect(onSetAffixSlot).toHaveBeenLastCalledWith(7, {
      affix_id: "Strength2",
      range: 0.5,
      slot: 1,
    });

    fireEvent.change(screen.getByLabelText("Prefix 1"), { target: { value: "" } });
    expect(onSetAffixSlot).toHaveBeenLastCalledWith(7, { affix_id: null, range: 0.5, slot: 0 });
  });

  it("has no sorting for a cluster jewel", () => {
    renderSlots({
      cluster: { max_passives: 3, min_passives: 2, passive_count: 2, skill_id: null, skills: [] },
    });
    expect(screen.queryByText("Modifier sorting:")).toBeNull();
  });
});
