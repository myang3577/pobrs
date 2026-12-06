// Keeps the shared item pool and the item references of every set consistent.
/* oxlint-disable unicorn/no-null */

// A short ternary keeps the socket update flat.
/* oxlint-disable eslint/no-ternary */

// Map helpers collect set membership for each pool item.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemSetSnapshot, ItemSlotRef, TreeSpecSnapshot } from "./snapshots";
import { attachSetSnapshots, getSetSnapshots } from "./snapshots";
import type { BuildView } from "../../types";

function recordPoolMembership(
  setsById: Map<number, number[]>,
  poolIds: ReadonlySet<number>,
  entry: { readonly list: readonly ItemSlotRef[]; readonly setId: number },
): void {
  for (const item of entry.list) {
    if (poolIds.has(item.id)) {
      const ids = setsById.get(item.id) ?? [];
      if (!ids.includes(entry.setId)) {
        ids.push(entry.setId);
      }
      setsById.set(item.id, ids);
    }
  }
}

/**
 * Drops active items that are no longer in the pool and refreshes `equipped_slot` and
 * `used_in_sets` of each pool item from the active and inactive item sets.
 */
function syncItemsPool(
  build: BuildView,
  activeSetId: number,
  inactive: Readonly<Record<number, ItemSetSnapshot>>,
): BuildView {
  const poolIds = new Set(build.all_items.map((item) => item.id));
  const items = build.items.filter((item) => poolIds.has(item.id));
  const slotById = new Map(items.map((item) => [item.id, item.slot]));
  const setsById = new Map<number, number[]>();
  recordPoolMembership(setsById, poolIds, { list: items, setId: activeSetId });
  for (const [idText, snapshot] of Object.entries(inactive)) {
    recordPoolMembership(setsById, poolIds, { list: snapshot.items, setId: Number(idText) });
  }
  const all_items = build.all_items.map((item) => ({
    ...item,
    equipped_slot: slotById.get(item.id) ?? null,
    used_in_sets: (setsById.get(item.id) ?? []).toSorted((left, right) => left - right),
  }));
  return { ...build, all_items, items };
}

/** Removes a deleted pool item from every inactive item set and tree spec of `edited`. */
function forgetPoolItem(build: BuildView, edited: BuildView, itemId: number): BuildView {
  const snapshots = getSetSnapshots(build);
  const item_set: Record<number, ItemSetSnapshot> = {};
  for (const [key, value] of Object.entries(snapshots.item_set)) {
    item_set[Number(key)] = { ...value, items: value.items.filter((ref) => ref.id !== itemId) };
  }
  const tree_spec: Record<number, TreeSpecSnapshot> = {};
  for (const [key, value] of Object.entries(snapshots.tree_spec)) {
    const jewel_sockets = value.jewel_sockets.map((socket) =>
      socket.item_id === itemId ? { ...socket, item_id: null, item_title: null } : socket,
    );
    tree_spec[Number(key)] = { ...value, jewel_sockets };
  }
  return attachSetSnapshots(edited, { ...snapshots, item_set, tree_spec });
}

export { forgetPoolItem, syncItemsPool };
