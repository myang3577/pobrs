// Test fixtures mirror Rust Option<T> null payloads and IPC numbers.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { BuildItemView, TreeJewelSocketView } from "../../../../backend/types";
import { describe, expect, it, vi } from "vitest";
import { fireEvent, render, screen, within } from "@testing-library/react";
import {
  parseMockItemControls,
  parseMockItemCraftState,
} from "../../../../backend/mock-build/item-controls";
import { ItemPool } from "../ItemPool";
import type { Mock } from "vitest";
import { createDeferred } from "../../../../testing/test-support";

interface PoolItemSpec {
  readonly id: number;
  readonly rarity: string;
  readonly name: string;
  readonly base: string;
  readonly slots?: readonly string[];
  readonly equippedSlot?: string;
  readonly isJewel?: boolean;
  readonly usedInSpecs?: readonly number[];
}

function poolItem(spec: PoolItemSpec): BuildItemView {
  const raw = `Rarity: ${spec.rarity}\n${spec.name}\n${spec.base}`;
  let usedInSets: readonly number[] = [];
  if (spec.equippedSlot !== undefined) {
    usedInSets = [1];
  }
  return {
    compatible_slots: spec.slots ?? [],
    controls: parseMockItemControls("poe1", raw),
    craft_state: { ...parseMockItemCraftState("poe1", raw), base_name: spec.base },
    equipped_slot: spec.equippedSlot ?? null,
    id: spec.id,
    is_jewel: spec.isJewel ?? false,
    raw,
    title: `${spec.name} — ${spec.base}`,
    used_in_sets: usedInSets,
    used_in_specs: spec.usedInSpecs ?? [],
  };
}

const RINGS = ["Ring 1", "Ring 2"];
const WEAPONS = ["Weapon 1", "Weapon 2", "Weapon 1 Swap", "Weapon 2 Swap"];

const DOOM_LOOP = poolItem({
  base: "Iron Ring",
  id: 1,
  name: "Doom Loop",
  rarity: "RARE",
  slots: RINGS,
});
const ANDVARIUS = poolItem({
  base: "Gold Ring",
  id: 2,
  name: "Andvarius",
  rarity: "UNIQUE",
  slots: RINGS,
});
const PLAIN_SASH = poolItem({
  base: "Heavy Belt",
  id: 3,
  name: "Plain Sash",
  rarity: "NORMAL",
  slots: ["Belt"],
});
const AMULET = poolItem({
  base: "Jade Amulet",
  equippedSlot: "Amulet",
  id: 4,
  name: "Azure Amulet",
  rarity: "MAGIC",
  slots: ["Amulet"],
});
const SOCKETED = poolItem({
  base: "Cobalt Jewel",
  id: 5,
  isJewel: true,
  name: "Grim Eye",
  rarity: "RARE",
});
const AXE = poolItem({
  base: "Siege Axe",
  id: 6,
  name: "Storm Cleaver",
  rarity: "MAGIC",
  slots: WEAPONS,
});

const ITEMS = [DOOM_LOOP, ANDVARIUS, PLAIN_SASH, AMULET, SOCKETED, AXE];
const SOCKETS: readonly TreeJewelSocketView[] = [
  { item_id: 5, item_title: "Grim Eye", node_id: 26_725, node_name: "Jewel Socket" },
];

interface PoolHandlers {
  readonly handleDeleteItem: Mock<(itemId: number) => Promise<boolean>>;
  readonly handleEquipPoolItem: Mock<(itemId: number, slot: string) => Promise<boolean>>;
  readonly rerender: (next: PoolOptions) => void;
}

interface PoolOptions {
  readonly items?: readonly BuildItemView[];
  readonly canEdit?: boolean;
  readonly useSecondWeaponSet?: boolean;
  readonly onDeleteItem?: (itemId: number) => Promise<boolean>;
}

function renderPool(options: PoolOptions = {}): PoolHandlers {
  const handleDeleteItem = vi.fn<(itemId: number) => Promise<boolean>>().mockResolvedValue(true);
  const handleEquipPoolItem = vi
    .fn<(itemId: number, slot: string) => Promise<boolean>>()
    .mockResolvedValue(true);
  const noopEdit = vi.fn<() => Promise<boolean>>().mockResolvedValue(true);
  function element(opts: PoolOptions): React.JSX.Element {
    return (
      <ItemPool
        game="poe1"
        allItems={opts.items ?? ITEMS}
        jewelSockets={SOCKETS}
        useSecondWeaponSet={opts.useSecondWeaponSet ?? false}
        canEdit={opts.canEdit ?? true}
        onAddItem={noopEdit}
        onUpdateItemById={noopEdit}
        onDeleteItem={opts.onDeleteItem ?? handleDeleteItem}
        onEquipPoolItem={handleEquipPoolItem}
      />
    );
  }
  const { rerender } = render(element(options));
  return {
    handleDeleteItem,
    handleEquipPoolItem,
    rerender: (next) => {
      rerender(element({ ...options, ...next }));
    },
  };
}

function rowTitles(): readonly string[] {
  const list = screen.getByRole("list", { name: "Pool items" });
  return within(list)
    .getAllByRole("listitem")
    .map((row) => row.querySelector(".item-pool-info button")?.textContent ?? "");
}

function sortBy(value: string): void {
  fireEvent.change(screen.getByLabelText("Sort item pool"), { target: { value } });
}

function rowInfo(title: string): HTMLElement {
  const info = screen.getByRole("button", { name: title }).closest<HTMLElement>(".item-pool-info");
  if (info === null) {
    throw new Error(`no pool row for ${title}`);
  }
  return info;
}

describe("item pool sort", () => {
  it("keeps the pool order by default and sorts by name", () => {
    renderPool();
    expect(rowTitles()).toStrictEqual([
      DOOM_LOOP.title,
      ANDVARIUS.title,
      PLAIN_SASH.title,
      AXE.title,
    ]);
    sortBy("name");
    expect(rowTitles()).toStrictEqual([
      ANDVARIUS.title,
      DOOM_LOOP.title,
      PLAIN_SASH.title,
      AXE.title,
    ]);
  });

  it("sorts by base and by rarity from unique to normal", () => {
    renderPool();
    sortBy("base");
    expect(rowTitles()).toStrictEqual([
      ANDVARIUS.title,
      PLAIN_SASH.title,
      DOOM_LOOP.title,
      AXE.title,
    ]);
    sortBy("rarity");
    expect(rowTitles()).toStrictEqual([
      ANDVARIUS.title,
      DOOM_LOOP.title,
      AXE.title,
      PLAIN_SASH.title,
    ]);
  });
});

describe("item pool Delete Unused", () => {
  it("deletes only items that no item set or jewel socket uses after a confirm", async () => {
    const { handleDeleteItem: onDeleteItem } = renderPool();
    fireEvent.click(screen.getByRole("button", { name: "Delete Unused (4)" }));
    expect(onDeleteItem).not.toHaveBeenCalled();
    fireEvent.click(screen.getByRole("button", { name: "Confirm Delete?" }));
    await vi.waitFor(() => {
      expect(onDeleteItem.mock.calls).toStrictEqual([[1], [2], [3], [6]]);
    });
  });

  it("cancels the confirm step and disables the action without unused items", () => {
    const { handleDeleteItem: onDeleteItem } = renderPool();
    fireEvent.click(screen.getByRole("button", { name: "Delete Unused (4)" }));
    fireEvent.click(screen.getByRole("button", { name: "Cancel" }));
    expect(onDeleteItem).not.toHaveBeenCalled();
  });

  it("disables the action when every item is in use, including jewels in inactive tree specs", () => {
    const inactiveJewel = poolItem({
      base: "Crimson Jewel",
      id: 7,
      isJewel: true,
      name: "Spec Two Eye",
      rarity: "RARE",
      usedInSpecs: [2],
    });
    renderPool({ items: [AMULET, SOCKETED, inactiveJewel] });
    expect(screen.queryByRole("list", { name: "Pool items" })?.textContent).toBe("");
    expect(
      screen.getByRole<HTMLButtonElement>("button", { name: "Delete Unused (0)" }).disabled,
    ).toBe(true);
  });

  it("runs deletes sequentially and stops on the first failure", async () => {
    const first = createDeferred<boolean>();
    const onDeleteItem = vi
      .fn<(itemId: number) => Promise<boolean>>()
      .mockReturnValueOnce(first.promise)
      .mockResolvedValueOnce(false);
    renderPool({ items: [DOOM_LOOP, ANDVARIUS, PLAIN_SASH], onDeleteItem });
    fireEvent.click(screen.getByRole("button", { name: "Delete Unused (3)" }));
    fireEvent.click(screen.getByRole("button", { name: "Confirm Delete?" }));
    expect(onDeleteItem.mock.calls).toStrictEqual([[1]]);
    first.resolve(true);
    await vi.waitFor(() => {
      expect(onDeleteItem.mock.calls).toStrictEqual([[1], [2]]);
    });
  });

  it("resets an armed confirmation when the unused item list changes", () => {
    const { rerender } = renderPool({ items: [DOOM_LOOP, ANDVARIUS] });
    fireEvent.click(screen.getByRole("button", { name: "Delete Unused (2)" }));
    expect(screen.getByRole("button", { name: "Confirm Delete?" })).toBeDefined();
    rerender({ items: [DOOM_LOOP] });
    expect(screen.queryByRole("button", { name: "Confirm Delete?" })).toBeNull();
    expect(screen.getByRole("button", { name: "Delete Unused (1)" })).toBeDefined();
  });
});

describe("item pool Ctrl+click quick-equip", () => {
  it("equips into the first empty compatible slot on Ctrl+click and Cmd+click", async () => {
    const { handleEquipPoolItem: onEquipPoolItem } = renderPool();
    expect(rowInfo(DOOM_LOOP.title).title).toBe("Ctrl+click to quick-equip into Ring 1");
    fireEvent.click(screen.getByRole("button", { name: DOOM_LOOP.title }), { ctrlKey: true });
    await vi.waitFor(() => {
      expect(onEquipPoolItem).toHaveBeenCalledWith(1, "Ring 1");
    });
    // The pool takes one edit at a time.
    await vi.waitFor(() => {
      expect(
        screen.getByRole<HTMLButtonElement>("button", { name: /^Delete Unused/u }).disabled,
      ).toBe(false);
    });
    fireEvent.click(screen.getByRole("button", { name: PLAIN_SASH.title }), { metaKey: true });
    await vi.waitFor(() => {
      expect(onEquipPoolItem).toHaveBeenLastCalledWith(3, "Belt");
    });
  });

  it("equips weapons into the active weapon set", async () => {
    const { handleEquipPoolItem: onEquipPoolItem } = renderPool({ useSecondWeaponSet: true });
    fireEvent.click(screen.getByRole("button", { name: AXE.title }), { ctrlKey: true });
    await vi.waitFor(() => {
      expect(onEquipPoolItem).toHaveBeenCalledWith(6, "Weapon 1 Swap");
    });
  });

  it("does not equip on plain, extra-modifier, or read-only clicks", () => {
    const { handleEquipPoolItem: onEquipPoolItem, rerender } = renderPool();
    const ring = screen.getByRole("button", { name: DOOM_LOOP.title });
    fireEvent.click(ring, { ctrlKey: true, shiftKey: true });
    fireEvent.click(ring, { altKey: true, ctrlKey: true });
    fireEvent.click(screen.getByRole("button", { name: ANDVARIUS.title }));
    rerender({ canEdit: false });
    expect(rowInfo(DOOM_LOOP.title).title).toBe("");
    fireEvent.click(ring, { ctrlKey: true });
    expect(onEquipPoolItem).not.toHaveBeenCalled();
  });
});
