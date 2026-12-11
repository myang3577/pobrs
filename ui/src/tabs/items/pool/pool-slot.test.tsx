// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Test bodies read as one sequence of user steps.
/* oxlint-disable eslint/max-statements, typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game, TreeJewelSocketView } from "../../../backend/types";
import { act, fireEvent, render, screen } from "@testing-library/react";
import { describe, expect, it, vi } from "vitest";
import {
  parseMockItemControls,
  parseMockItemCraftState,
} from "../../../backend/mock-build/item-controls";
import { ItemPool } from "./ItemPool";
import { compatibleSlotsForItem } from "../../../header/item-slots";
import { createDeferred } from "../../../testing/test-support";
import { equipmentSlots } from "../doll/slots/equipment-slots";
import { poolPreviewSlots } from "./pool-slot";

interface PoolItemSpec {
  readonly game: Game;
  readonly id: number;
  readonly raw: string;
}

function makePoolItem({ game, id, raw }: PoolItemSpec): BuildItemView {
  const craft_state = parseMockItemCraftState(game, raw);
  return {
    compatible_slots: compatibleSlotsForItem({
      baseName: craft_state.base_name,
      game,
      isJewel: false,
      raw,
    }),
    controls: parseMockItemControls(game, raw),
    craft_state,
    equipped_slot: null,
    id,
    is_jewel: false,
    raw,
    title: `${craft_state.name} — ${craft_state.base_name}`,
    used_in_sets: [],
  };
}

const EMPTY_SOCKETS: readonly TreeJewelSocketView[] = [];
const SAMPLE_POOL_ITEMS: readonly BuildItemView[] = [
  makePoolItem({
    game: "poe1",
    id: 1,
    raw: "Rarity: RARE\nTitan Cord\nLeather Belt\n+60 to maximum Life",
  }),
  makePoolItem({
    game: "poe1",
    id: 2,
    raw: "Rarity: RARE\nIron Shell\nAstral Plate\n+60 to maximum Life",
  }),
];

function optionValuesOf(label: string): readonly string[] {
  const select = screen.getByLabelText<HTMLSelectElement>(label);
  return [...select.options].map((option) => option.value);
}

function renderPool(
  canEdit: boolean,
  onDuplicate = vi.fn<(itemId: number) => Promise<boolean>>().mockResolvedValue(true),
): ReturnType<typeof render> {
  return render(
    <ItemPool
      game="poe1"
      allItems={SAMPLE_POOL_ITEMS}
      jewelSockets={EMPTY_SOCKETS}
      canEdit={canEdit}
      onAddItem={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
      onUpdateItemById={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
      onDeleteItem={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
      onEquipPoolItem={vi.fn<() => Promise<boolean>>().mockResolvedValue(true)}
      onDuplicatePoolItem={onDuplicate}
    />,
  );
}

describe("pool slot filtering, PoE 2 preview slots, and row guards", () => {
  it("compares PoE 2 Sceptre, Quarterstaff, Talisman, and both rings with free rings first", () => {
    const slots = equipmentSlots("poe2", { flags: {}, tree_version: "0_5" });
    const sceptre = makePoolItem({
      game: "poe2",
      id: 1,
      raw: "Rarity: RARE\nSoul Rod\nRattling Sceptre\n+20 to Spirit",
    });
    const qstaff = makePoolItem({
      game: "poe2",
      id: 2,
      raw: "Rarity: RARE\nStorm Staff\nLong Quarterstaff\n+10 to Strength",
    });
    const talisman = makePoolItem({
      game: "poe2",
      id: 3,
      raw: "Rarity: RARE\nWild Fang\nFeral Talisman\n+10 to Strength",
    });
    const ring = makePoolItem({
      game: "poe2",
      id: 4,
      raw: "Rarity: RARE\nIron Band\nIron Ring\n+10 to Strength",
    });

    expect([
      poolPreviewSlots(sceptre, { game: "poe2", occupiedSlots: new Set(), slots }),
      poolPreviewSlots(qstaff, { game: "poe2", occupiedSlots: new Set(), slots }),
      poolPreviewSlots(talisman, { game: "poe2", occupiedSlots: new Set(), slots }),
      poolPreviewSlots(ring, { game: "poe2", occupiedSlots: new Set(["Ring 1"]), slots }),
    ]).toStrictEqual([["Weapon 2"], ["Weapon 1"], ["Weapon 1"], ["Ring 2", "Ring 1"]]);
  });

  it("restricts Equip to… options to compatible slots and clears hover card on leave", () => {
    renderPool(true);
    expect(optionValuesOf("Equip Titan Cord — Leather Belt to slot")).toStrictEqual(["", "Belt"]);
    expect(optionValuesOf("Equip Iron Shell — Astral Plate to slot")).toStrictEqual([
      "",
      "Body Armour",
    ]);

    const beltTitleBtn = screen.getByRole("button", { name: "Titan Cord — Leather Belt" });
    fireEvent.mouseEnter(beltTitleBtn);
    expect(screen.getByLabelText("Item card")).toBeDefined();
    fireEvent.mouseLeave(beltTitleBtn);
    expect(screen.queryByLabelText("Item card")).toBeNull();
  });

  it("guards Duplicate double-click and respects disabled editing on title click", async () => {
    const pending = createDeferred<boolean>();
    const onDuplicate = vi
      .fn<(itemId: number) => Promise<boolean>>()
      .mockReturnValue(pending.promise);
    const view = renderPool(true, onDuplicate);

    const dupBtn = screen.getByRole<HTMLButtonElement>("button", {
      name: "Duplicate Titan Cord — Leather Belt",
    });
    fireEvent.click(dupBtn);
    fireEvent.click(dupBtn);
    expect([dupBtn.disabled, onDuplicate.mock.calls]).toStrictEqual([true, [[1]]]);
    await act(async () => {
      pending.resolve(true);
      await pending.promise;
    });
    view.unmount();

    renderPool(false);
    fireEvent.click(screen.getByRole("button", { name: "Titan Cord — Leather Belt" }));
    expect(screen.queryByLabelText("Edit pool item text")).toBeNull();
  });
});
