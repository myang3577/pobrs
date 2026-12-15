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
import { compatibleSlotsForItem } from "../../../header/item-slots";
import { createDeferred } from "../../../testing/test-support";
import { equipmentSlots } from "../slots/equipment-slots";
import { poolElement } from "./pool-fixture";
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
    first_equipped: null,
    id,
    is_jewel: false,
    name: `${craft_state.name}, ${craft_state.base_name}`,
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

function renderPool(
  canEdit: boolean,
  onSortItems = vi.fn<() => Promise<boolean>>().mockResolvedValue(true),
): ReturnType<typeof render> {
  return render(
    poolElement({
      allItems: SAMPLE_POOL_ITEMS,
      canEdit,
      jewelSockets: EMPTY_SOCKETS,
      onEquipPoolItem: vi.fn<() => Promise<boolean>>().mockResolvedValue(true),
      onSortItems,
    }),
  );
}

describe("pool preview slots and row guards", () => {
  it("compares PoE 2 Sceptre, Quarterstaff, Talisman, and both rings with free rings first", () => {
    const slots = equipmentSlots("poe2", {
      equipment_slots: [
        "Ring 1",
        "Ring 2",
        "Weapon 1",
        "Weapon 2",
        "Weapon 1 Swap",
        "Weapon 2 Swap",
      ],
    });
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
      poolPreviewSlots(sceptre, { occupiedSlots: new Set(), slots }),
      poolPreviewSlots(qstaff, { occupiedSlots: new Set(), slots }),
      poolPreviewSlots(talisman, { occupiedSlots: new Set(), slots }),
      poolPreviewSlots(ring, { occupiedSlots: new Set(["Ring 1"]), slots }),
    ]).toStrictEqual([["Weapon 2"], ["Weapon 1"], ["Weapon 1"], ["Ring 2", "Ring 1"]]);
  });

  it("shows hover item card and clears it on leave", () => {
    renderPool(true);
    const beltBtn = screen.getByRole("button", { name: /^Titan Cord, Leather Belt/u });
    fireEvent.mouseEnter(beltBtn);
    expect(screen.getByLabelText("Item card")).toBeDefined();
    fireEvent.mouseLeave(beltBtn);
    expect(screen.queryByLabelText("Item card")).toBeNull();
  });

  it("guards concurrent toolbar edits and respects disabled editing on double-click", async () => {
    const pending = createDeferred<boolean>();
    const onSort = vi.fn<() => Promise<boolean>>().mockReturnValue(pending.promise);
    const view = renderPool(true, onSort);

    const sortBtn = screen.getByRole<HTMLButtonElement>("button", { name: "Sort" });
    fireEvent.click(sortBtn);
    fireEvent.click(sortBtn);
    expect([sortBtn.disabled, onSort.mock.calls.length]).toStrictEqual([true, 1]);
    await act(async () => {
      pending.resolve(true);
      await pending.promise;
    });
    view.unmount();

    renderPool(false);
    fireEvent.doubleClick(screen.getByRole("button", { name: /^Titan Cord, Leather Belt/u }));
    expect(screen.queryByLabelText("Edit pool item text")).toBeNull();
  });
});
