// Item IDs are small literals; drag-and-drop scenarios read as one sequence.
/* oxlint-disable eslint/max-statements, eslint/no-magic-numbers */

import {
  ANDVARIUS,
  DOOM_LOOP,
  PLAIN_SASH,
  closestListItem,
  dragElement,
  rowButton,
  waitForIdlePoolToolbar,
} from "./pool-list-fixture";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { Mock } from "vitest";
import { SharedItemList } from "../shared/SharedItemList";
import type { SharedItems } from "../shared/use-shared-items";
import { SlotItemSelect } from "../../slots/SlotItemSelect";
import { UniquePickerRow } from "../../uniques/UniquePickerRow";
import { mockUniques } from "../../../../backend/mock-build/base-items";
import { poolElement } from "../pool-fixture";

const ITEMS = [DOOM_LOOP, ANDVARIUS, PLAIN_SASH];
const RING_SLOTS = ["Ring 1", "Ring 2"];
const NONE_SOCKETED: ReadonlySet<number> = new Set();

type MoveFn = (itemId: number, beforeId: number) => Promise<boolean>;
type EquipFn = (itemId: number, slot: string) => Promise<boolean>;
type EquipCustomFn = (slot: string, rawText: string) => Promise<boolean>;
type AddFn = (rawText: string) => Promise<boolean>;
type AddSharedFn = (sharedId: number) => Promise<boolean>;

function row(title: string): HTMLElement {
  return closestListItem(rowButton(title));
}

function buttonRow(name: string): HTMLElement {
  return closestListItem(screen.getByRole("button", { name }));
}

const SHARED_RING_RAW = "Rarity: RARE\nShared Loop\nIron Ring\n+20 to Strength";
const KALANDRA = mockUniques("poe1").find((entry) => entry.name === "Kalandra's Touch");

function makeSharedState(
  shareItem: (itemId: number) => void,
  shareRaw: (rawText: string) => void,
): SharedItems {
  return {
    error: "",
    handleRemove: vi.fn<(id: number) => void>(),
    handleShare: shareItem,
    handleShareRaw: shareRaw,
    items: [{ id: 42, name: "Shared Loop, Iron Ring", raw: SHARED_RING_RAW }],
  };
}

function renderAllTargets(): {
  readonly addItem: Mock<AddFn>;
  readonly addShared: Mock<AddSharedFn>;
  readonly equip: Mock<EquipFn>;
  readonly equipCustom: Mock<EquipCustomFn>;
  readonly move: Mock<MoveFn>;
  readonly shareItem: Mock<(itemId: number) => void>;
  readonly shareRaw: Mock<(rawText: string) => void>;
} {
  if (KALANDRA === undefined) {
    throw new Error("missing Kalandra's Touch fixture");
  }
  const addItem = vi.fn<AddFn>().mockResolvedValue(true);
  const addShared = vi.fn<AddSharedFn>().mockResolvedValue(true);
  const equip = vi.fn<EquipFn>().mockResolvedValue(true);
  const equipCustom = vi.fn<EquipCustomFn>().mockResolvedValue(true);
  const move = vi.fn<MoveFn>().mockResolvedValue(true);
  const shareItem = vi.fn<(itemId: number) => void>();
  const shareRaw = vi.fn<(rawText: string) => void>();
  const shared = makeSharedState(shareItem, shareRaw);
  const pool = poolElement({
    allItems: ITEMS,
    canEdit: true,
    jewelSockets: [],
    onAddItem: addItem,
    onAddSharedItem: addShared,
    onEquipPoolItem: equip,
    onMoveItem: move,
  });
  render(
    <>
      <SlotItemSelect
        slot="Ring 1"
        label="Ring 1"
        item={undefined}
        allItems={ITEMS}
        socketedIds={NONE_SOCKETED}
        onOpenItem={vi.fn<(itemId: number) => void>()}
        onEquip={equip}
        onEquipCustom={equipCustom}
        onUnequip={vi.fn<(slot: string) => Promise<boolean>>()}
      />
      {pool}
      <ul>
        <UniquePickerRow
          game="poe1"
          row={KALANDRA}
          selected={false}
          canEdit
          weaponSet={1}
          slots={RING_SLOTS}
          onSelect={vi.fn<(raw: string) => void>()}
          onPick={vi.fn<() => void>()}
          onPreview={vi.fn<() => void>()}
          onPreviewEnd={vi.fn<() => void>()}
        />
      </ul>
      <SharedItemList game="poe1" shared={shared} />
    </>,
  );
  return { addItem, addShared, equip, equipCustom, move, shareItem, shareRaw };
}

describe("cross-list item drag and drop", () => {
  it("moves a dragged pool item before another row only under Any Loadout", async () => {
    const { move } = renderAllTargets();
    dragElement(row(PLAIN_SASH.name), row(DOOM_LOOP.name));
    await vi.waitFor(() => {
      expect(move).toHaveBeenCalledWith(PLAIN_SASH.id, DOOM_LOOP.id);
    });

    fireEvent.change(screen.getByLabelText("Filter item pool by loadout"), {
      target: { value: "Unused Items" },
    });
    move.mockClear();
    dragElement(row(PLAIN_SASH.name), row(DOOM_LOOP.name));
    expect(move).not.toHaveBeenCalled();
  });

  it("equips pool, database, and shared items dropped on compatible slots", async () => {
    const { equip, equipCustom } = renderAllTargets();
    const ringSlot = screen.getByRole("combobox", { name: "Item in Ring 1" });

    dragElement(row(PLAIN_SASH.name), ringSlot);
    dragElement(row(ANDVARIUS.name), ringSlot);
    await vi.waitFor(() => {
      expect(equip.mock.calls).toStrictEqual([[ANDVARIUS.id, "Ring 1"]]);
    });

    dragElement(buttonRow("Kalandra's Touch, Ring"), ringSlot);
    dragElement(buttonRow("Shared Loop, Iron Ring"), ringSlot);
    await vi.waitFor(() => {
      expect(equipCustom.mock.calls).toStrictEqual([
        ["Ring 1", KALANDRA?.raw],
        ["Ring 1", SHARED_RING_RAW],
      ]);
    });
  });

  it("adds database and shared items to the pool and shares pool and database items", async () => {
    const { addItem, addShared, shareItem, shareRaw } = renderAllTargets();
    const poolSection = screen.getByRole("region", { name: "Item and jewel pool" });
    const sharedSection = screen.getByRole("region", { name: "Shared items" });
    const uniqueLi = buttonRow("Kalandra's Touch, Ring");
    const sharedLi = buttonRow("Shared Loop, Iron Ring");

    dragElement(uniqueLi, poolSection);
    await vi.waitFor(() => {
      expect(addItem).toHaveBeenCalledWith(KALANDRA?.raw);
    });
    await waitForIdlePoolToolbar();
    dragElement(sharedLi, poolSection);
    await vi.waitFor(() => {
      expect(addShared).toHaveBeenCalledWith(42);
    });

    dragElement(row(DOOM_LOOP.name), sharedSection);
    dragElement(uniqueLi, sharedSection);
    expect(shareItem).toHaveBeenCalledWith(DOOM_LOOP.id);
    expect(shareRaw).toHaveBeenCalledWith(KALANDRA?.raw);
  });
});
