import type { BuildItemView, BuildView, Game } from "../../types";
import type { SharedItemSet, SharedItemSetCommands, SharedItemSetEdit } from "./types";
import { attachSetSnapshots, createSet, getSetSnapshots } from "../../mock-build/sets";
import { captureSnapshot, storeSnapshot } from "../../mock-build/sets/snapshots";
import { copyPoolItem, nextItemId, syncJewelItems } from "../../mock-build/item-pool";
import type { ItemSlotRef } from "../../mock-build/sets/snapshots";
import type { SharedItemMockContext } from "../mock-shared";

interface SharedSlot {
  readonly ref: ItemSlotRef;
  readonly item: BuildItemView;
}

interface SavedItemSet {
  readonly id: number;
  readonly title: string;
  readonly slots: readonly SharedSlot[];
}

const FIRST_POSITION = 1;
const INITIAL_ID = 0;
const NO_ENTRIES = 0;

function view(shared: SavedItemSet): SharedItemSet {
  return {
    id: shared.id,
    slots: shared.slots.map(({ ref, item }) => `${ref.slot}: ${item.title}`),
    title: shared.title,
  };
}

function indexOf(position: number, length: number): number {
  if (position < FIRST_POSITION || position > length) {
    throw new Error("Invalid item set position.");
  }
  return position - FIRST_POSITION;
}

function itemRefs(build: BuildView, id: number): readonly ItemSlotRef[] {
  if (id !== build.active_item_set) {
    return getSetSnapshots(build).item_set[id]?.items ?? [];
  }
  const active = captureSnapshot(build, "item_set");
  if (active.kind === "item_set") {
    return active.data.items;
  }
  return [];
}

function copySlots(build: BuildView, id: number): readonly SharedSlot[] {
  return itemRefs(build, id).flatMap((ref) => {
    const item = build.all_items.find((entry) => entry.id === ref.id);
    if (item === undefined) {
      return [];
    }
    return [{ item, ref }];
  });
}

function placeSet(build: BuildView, shared: SavedItemSet, position: number): BuildView {
  const next = createSet(build, { activate: false, kind: "item_set", title: shared.title });
  const set = next.item_sets.at(-FIRST_POSITION);
  if (set === undefined) {
    throw new Error("Item set is missing.");
  }
  const otherSets = next.item_sets.slice(NO_ENTRIES, -FIRST_POSITION);
  const item_sets = otherSets.toSpliced(indexOf(position, next.item_sets.length), NO_ENTRIES, set);
  const firstId = nextItemId(next.all_items);
  const copies = shared.slots.map(
    ({ item, ref }, index) =>
      ({
        item: copyPoolItem(item, firstId + index, [set.id]),
        ref: { ...ref, id: firstId + index },
      }) as const,
  );
  const all_items = [...next.all_items, ...copies.map(({ item }) => item)];
  return attachSetSnapshots(
    { ...next, all_items, item_sets, jewel_items: syncJewelItems(all_items) },
    storeSnapshot(getSetSnapshots(next), set.id, {
      data: { items: copies.map(({ ref }) => ref), weapon_set: FIRST_POSITION },
      kind: "item_set",
    }),
  );
}

function removeSet(sets: readonly SavedItemSet[], index: number): readonly SavedItemSet[] {
  return sets.toSpliced(index, FIRST_POSITION);
}

function editSet(sets: readonly SavedItemSet[], edit: SharedItemSetEdit): readonly SavedItemSet[] {
  const from = sets.findIndex((set) => set.id === edit.id);
  const item = sets[from];
  if (item === undefined) {
    throw new Error(`Shared item set ${edit.id} not found.`);
  }
  switch (edit.action) {
    case "rename": {
      return sets.with(from, { ...item, title: edit.title });
    }
    case "delete": {
      return removeSet(sets, from);
    }
    case "move": {
      return removeSet(sets, from).toSpliced(indexOf(edit.position, sets.length), NO_ENTRIES, item);
    }
    default: {
      throw new Error("Invalid shared item set edit.");
    }
  }
}

function createSharedItemSetMocks({
  requireBuild,
  edit,
}: SharedItemMockContext): SharedItemSetCommands {
  const sets: Record<Game, readonly SavedItemSet[]> = { poe1: [], poe2: [] };
  return {
    addSharedItemSet: async (id, position) => {
      await Promise.resolve();
      return edit((build) => {
        const shared = sets[build.game].find((item) => item.id === id);
        if (shared === undefined) {
          throw new Error(`Shared item set ${id} not found.`);
        }
        return placeSet(build, shared, position);
      });
    },
    editSharedItemSet: async (change) => {
      await Promise.resolve();
      const { game } = requireBuild();
      sets[game] = editSet(sets[game], change);
      return sets[game].map((set) => view(set));
    },
    listSharedItemSets: async (game) => {
      await Promise.resolve();
      return sets[game].map((set) => view(set));
    },
    shareItemSet: async (id, position) => {
      await Promise.resolve();
      const build = requireBuild();
      const set = build.item_sets.find((item) => item.id === id);
      if (set === undefined) {
        throw new Error(`Item set ${id} not found.`);
      }
      const list = sets[build.game];
      const sharedId = Math.max(INITIAL_ID, ...list.map((item) => item.id)) + FIRST_POSITION;
      sets[build.game] = list.toSpliced(
        indexOf(position, list.length + FIRST_POSITION),
        NO_ENTRIES,
        {
          id: sharedId,
          slots: copySlots(build, id),
          title: set.title,
        },
      );
      return sets[build.game].map((entry) => view(entry));
    },
  };
}

export { createSharedItemSetMocks };
