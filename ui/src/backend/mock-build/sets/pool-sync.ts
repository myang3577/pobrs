// Keeps the shared item pool and the item references of every set consistent.
/* oxlint-disable unicorn/no-null */

// A short ternary keeps the socket update flat.
/* oxlint-disable eslint/no-ternary */

// Map helpers collect set membership for each pool item.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildItemView,
  BuildView,
  EquippedSlot,
  ItemSetSummary,
  TreeJewelSocketView,
} from "../../types";
import type { ItemSetSnapshot, ItemSlotRef, TreeSpecSnapshot } from "./snapshots";
import { attachSetSnapshots, copySetSnapshots, getSetSnapshots } from "./snapshots";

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

const NOT_FOUND = -1;

function slotOrderIndex(equipmentSlots: readonly string[], slot: string): number {
  const index = equipmentSlots.indexOf(slot);
  return index === NOT_FOUND ? Number.MAX_SAFE_INTEGER : index;
}

function formatSlotLines(
  equipmentSlots: readonly string[],
  refs: readonly { readonly id: number; readonly slot: string }[],
  poolById: ReadonlyMap<number, BuildItemView>,
): readonly string[] {
  return refs
    .flatMap((ref, index) => {
      const item = poolById.get(ref.id);
      if (item === undefined) {
        return [];
      }
      return [
        {
          index,
          line: `${ref.slot}: ${item.title}`,
          order: slotOrderIndex(equipmentSlots, ref.slot),
        },
      ];
    })
    .toSorted((left, right) => left.order - right.order || left.index - right.index)
    .map((entry) => entry.line);
}

function itemSetSummaries(
  build: BuildView,
  activeSetId: number,
  inactive: Readonly<Record<number, ItemSetSnapshot>>,
): readonly ItemSetSummary[] {
  const poolById = new Map(build.all_items.map((item) => [item.id, item]));
  return build.item_sets.map((set) => ({
    id: set.id,
    slots: formatSlotLines(
      build.equipment_slots,
      set.id === activeSetId ? build.items : (inactive[set.id]?.items ?? []),
      poolById,
    ),
    title: set.title,
  }));
}

function itemSetSlotIds(
  build: BuildView,
  activeSetId: number,
  inactive: Readonly<Record<number, ItemSetSnapshot>>,
): BuildView["item_set_slots"] {
  return Object.fromEntries(
    build.item_sets.map(({ id }) => {
      const equipped = id === activeSetId ? build.items : (inactive[id]?.items ?? []);
      return [id, Object.fromEntries(equipped.map((item) => [item.slot, item.id]))];
    }),
  );
}

/**
 * Drops active items that are no longer in the pool and refreshes `equipped_slot`,
 * `used_in_sets`, and item-set tooltip slot summaries from the active and inactive item sets.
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
  const synced = { ...build, all_items, items };
  return {
    ...synced,
    item_set_slots: itemSetSlotIds(synced, activeSetId, inactive),
    item_sets: itemSetSummaries(synced, activeSetId, inactive),
  };
}

/**
 * Refreshes `item_sets[*].slots` and `item_set_slots` of `build` from its active and attached
 * inactive item sets.
 */
function syncBuildItemSetSlots(build: BuildView): BuildView {
  const snapshots = getSetSnapshots(build);
  return copySetSnapshots(build, {
    ...build,
    item_set_slots: itemSetSlotIds(build, build.active_item_set, snapshots.item_set),
    item_sets: itemSetSummaries(build, build.active_item_set, snapshots.item_set),
  });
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

function recordSpecMembership(
  specsById: Map<number, number[]>,
  poolIds: ReadonlySet<number>,
  entry: { readonly sockets: readonly TreeJewelSocketView[]; readonly specId: number },
): void {
  for (const socket of entry.sockets) {
    if (socket.item_id !== null && poolIds.has(socket.item_id)) {
      const ids = specsById.get(socket.item_id) ?? [];
      if (!ids.includes(entry.specId)) {
        ids.push(entry.specId);
      }
      specsById.set(socket.item_id, ids);
    }
  }
}

/** Refreshes `used_in_specs` of each pool item from the active and inactive tree specs. */
function syncTreeSpecUsage(
  build: BuildView,
  activeSpecId: number,
  inactive: Readonly<Record<number, TreeSpecSnapshot>>,
): BuildView {
  const poolIds = new Set(build.all_items.map((item) => item.id));
  const specsById = new Map<number, number[]>();
  recordSpecMembership(specsById, poolIds, { sockets: build.jewel_sockets, specId: activeSpecId });
  for (const [idText, snapshot] of Object.entries(inactive)) {
    recordSpecMembership(specsById, poolIds, {
      sockets: snapshot.jewel_sockets,
      specId: Number(idText),
    });
  }
  const all_items = build.all_items.map((item) => ({
    ...item,
    used_in_specs: (specsById.get(item.id) ?? []).toSorted((left, right) => left - right),
  }));
  return { ...build, all_items };
}

/** Refreshes `used_in_specs` of `build` from its active and attached inactive tree specs. */
function syncBuildTreeSpecUsage(build: BuildView): BuildView {
  const snapshots = getSetSnapshots(build);
  return copySetSnapshots(build, syncTreeSpecUsage(build, build.active_spec, snapshots.tree_spec));
}

const GEAR_SOCKET = /^.+ (?<kind>Abyssal|Jewel) Socket (?<number>\d+)$/u;
const WEAPON_SET_SUFFIX = / (?:Swap|Set 3)$/u;

/** Label of a slot in the slot list: `Abyssal #1` for a gear socket, `Weapon 1` for a swap slot. */
function slotLabel(slot: string): string {
  const socket = GEAR_SOCKET.exec(slot)?.groups;
  if (socket !== undefined) {
    return `${socket["kind"] ?? ""} #${socket["number"] ?? ""}`;
  }
  return slot.replace(WEAPON_SET_SUFFIX, "");
}

function firstEquippedOf(build: BuildView, item: BuildItemView): EquippedSlot | null {
  if (item.equipped_slot !== null) {
    return { item_set: null, label: slotLabel(item.equipped_slot) };
  }
  if (build.jewel_sockets.some((socket) => socket.item_id === item.id)) {
    return { item_set: null, label: "Socket" };
  }
  const inactive = Object.entries(getSetSnapshots(build).item_set).toSorted(
    ([left], [right]) => Number(left) - Number(right),
  );
  for (const [idText, snapshot] of inactive) {
    const ref = snapshot.items.find((entry) => entry.id === item.id);
    if (ref !== undefined && Number(idText) !== build.active_item_set) {
      return { item_set: Number(idText), label: slotLabel(ref.slot) };
    }
  }
  return null;
}

/** Refreshes `first_equipped` of each pool item from the item sets and the active tree. */
function syncFirstEquipped(build: BuildView): BuildView {
  const all_items = build.all_items.map((item) => ({
    ...item,
    first_equipped: firstEquippedOf(build, item),
  }));
  return copySetSnapshots(build, { ...build, all_items });
}

export {
  forgetPoolItem,
  syncBuildItemSetSlots,
  syncBuildTreeSpecUsage,
  syncFirstEquipped,
  syncItemsPool,
  syncTreeSpecUsage,
};
