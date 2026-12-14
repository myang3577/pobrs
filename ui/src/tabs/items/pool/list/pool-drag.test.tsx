// Item IDs are small literals.
/* oxlint-disable eslint/no-magic-numbers */

import { ANDVARIUS, DOOM_LOOP, PLAIN_SASH } from "./pool-list-fixture";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen } from "@testing-library/react";
import type { ItemPool } from "../ItemPool";
import type { Mock } from "vitest";
import type { ReactElement } from "react";
import { SlotItemSelect } from "../../slots/SlotItemSelect";
import { poolElement } from "../pool-fixture";

const ITEMS = [DOOM_LOOP, ANDVARIUS, PLAIN_SASH];
const DRAG_DATA = {
  dataTransfer: {
    dropEffect: "",
    effectAllowed: "",
    setData: vi.fn<(format: string, data: string) => void>(),
  },
};
const NONE_SOCKETED: ReadonlySet<number> = new Set();

type MoveFn = NonNullable<Parameters<typeof ItemPool>[0]["onMoveItem"]>;
type EquipFn = (itemId: number, slot: string) => Promise<boolean>;

function row(title: string): HTMLElement {
  const found = screen.getByRole("button", { name: title }).closest("li");
  if (found === null) {
    throw new Error(`no pool row for ${title}`);
  }
  return found;
}

function drag(from: HTMLElement, to: HTMLElement): void {
  fireEvent.dragStart(from, DRAG_DATA);
  fireEvent.dragOver(to, DRAG_DATA);
  fireEvent.drop(to, DRAG_DATA);
  fireEvent.dragEnd(from, DRAG_DATA);
}

function renderPoolAndSlot(): {
  readonly move: Mock<MoveFn>;
  readonly equip: Mock<EquipFn>;
} {
  const move = vi.fn<MoveFn>().mockResolvedValue(true);
  const equip = vi.fn<EquipFn>().mockResolvedValue(true);
  const pool: ReactElement = poolElement({
    allItems: ITEMS,
    canEdit: true,
    jewelSockets: [],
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
        onSelect={vi.fn<(slot: string) => void>()}
        onEquip={equip}
        onUnequip={vi.fn<(slot: string) => Promise<boolean>>()}
      />
      {pool}
    </>,
  );
  return { equip, move };
}

describe("item pool drag and drop", () => {
  it("moves a dragged item before the row that it is dropped on", async () => {
    const { move } = renderPoolAndSlot();
    drag(row(PLAIN_SASH.title), row(DOOM_LOOP.title));
    await vi.waitFor(() => {
      expect(move).toHaveBeenCalledWith(PLAIN_SASH.id, DOOM_LOOP.id);
    });
  });

  it("keeps the order while the list is sorted", () => {
    const { move } = renderPoolAndSlot();
    fireEvent.change(screen.getByLabelText("Sort item pool"), { target: { value: "name" } });
    drag(row(PLAIN_SASH.title), row(DOOM_LOOP.title));
    expect(move).not.toHaveBeenCalled();
  });

  it("equips an item that is dropped on a slot that it fits", async () => {
    const { equip } = renderPoolAndSlot();
    drag(row(PLAIN_SASH.title), screen.getByRole("combobox", { name: "Item in Ring 1" }));
    drag(row(ANDVARIUS.title), screen.getByRole("combobox", { name: "Item in Ring 1" }));
    await vi.waitFor(() => {
      expect(equip.mock.calls).toStrictEqual([[ANDVARIUS.id, "Ring 1"]]);
    });
  });
});
