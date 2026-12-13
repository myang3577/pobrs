// ReadonlySet is a built-in read-only collection; oxlint's parameter rule still flags it.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, TreeJewelSocketView } from "../../../backend/types";
import { MAX_COMPARE_SLOTS, isInactiveWeaponSlot } from "../card/slot-diff";
import { parseGearSocketSlot } from "../doll/slots/gear-sockets";

const EMPTY_LENGTH = 0;
const FIRST = 0;
const NO_SLOTS: readonly string[] = [];
const NO_OCCUPIED: ReadonlySet<string> = new Set();

interface PreviewSlotContext {
  readonly occupiedSlots?: ReadonlySet<string> | undefined;
  readonly slots: readonly string[];
  /** Active weapon set (`1..=3`). Defaults to `1`. */
  readonly weaponSet?: number | undefined;
}

const DEFAULT_WEAPON_SET = 1;

/** Whether `slot` is not of an inactive weapon set. */
function isShownCompareSlot(slot: string, weaponSet: number): boolean {
  return !isInactiveWeaponSlot(parseGearSocketSlot(slot)?.parent ?? slot, weaponSet);
}

/** Slots that the row's `Equip to…` selector offers for a pool item. */
function rowEquipSlots(item: BuildItemView, slots: readonly string[]): readonly string[] {
  return item.compatible_slots.filter((slot) => slots.includes(slot));
}

/**
 * Slots to compare when hovering a pool item, like PoB's item tooltip: every shown slot that
 * accepts it except its own slot, empty slots first, capped at {@link MAX_COMPARE_SLOTS}.
 * Jewels compare against the sockets of the equipped gear that they fit.
 */
function poolPreviewSlots(
  item: BuildItemView | undefined,
  ctx: PreviewSlotContext,
): readonly string[] {
  if (item === undefined) {
    return NO_SLOTS;
  }
  const occupied = ctx.occupiedSlots ?? NO_OCCUPIED;
  const weaponSet = ctx.weaponSet ?? DEFAULT_WEAPON_SET;
  const shown = rowEquipSlots(item, ctx.slots).filter(
    (slot) => slot !== item.equipped_slot && isShownCompareSlot(slot, weaponSet),
  );
  const empty = shown.filter((slot) => !occupied.has(slot));
  const filled = shown.filter((slot) => occupied.has(slot));
  return [...empty, ...filled].slice(FIRST, MAX_COMPARE_SLOTS);
}

/**
 * Slot that Ctrl+click equips an unequipped pool item into: the first slot of
 * {@link poolPreviewSlots}, so an empty slot of the active weapon set comes first. `undefined` for
 * an equipped item or when no shown slot accepts it.
 */
function quickEquipSlot(item: BuildItemView, ctx: PreviewSlotContext): string | undefined {
  if (item.equipped_slot !== null) {
    return undefined;
  }
  return poolPreviewSlots(item, ctx)[FIRST];
}

/** Set of currently equipped slots across all items in the build. */
function collectOccupiedSlots(allItems: readonly BuildItemView[]): ReadonlySet<string> {
  const occupied = new Set<string>();
  for (const item of allItems) {
    if (item.equipped_slot !== null) {
      occupied.add(item.equipped_slot);
    }
  }
  return occupied;
}

/** Set of item IDs socketed in passive tree jewel sockets. */
function collectSocketedIds(jewelSockets: readonly TreeJewelSocketView[]): ReadonlySet<number> {
  const ids = new Set<number>();
  for (const socket of jewelSockets) {
    if (socket.item_id !== null) {
      ids.add(socket.item_id);
    }
  }
  return ids;
}

type PoolFilter = "all" | "jewels" | "unequipped";

/** Whether a build item is referenced by any item set or tree spec jewel socket. */
function isItemInUse(item: BuildItemView, socketedIds: ReadonlySet<number>): boolean {
  return (
    item.used_in_sets.length > EMPTY_LENGTH ||
    (item.used_in_specs?.length ?? EMPTY_LENGTH) > EMPTY_LENGTH ||
    socketedIds.has(item.id)
  );
}

/** Whether a build item matches the selected pool filter tab. */
function matchesPoolFilter(
  item: BuildItemView,
  filter: PoolFilter,
  socketedIds: ReadonlySet<number>,
): boolean {
  if (filter === "jewels") {
    return item.is_jewel;
  }
  if (filter === "unequipped") {
    return !isItemInUse(item, socketedIds);
  }
  return true;
}

export {
  collectOccupiedSlots,
  collectSocketedIds,
  isItemInUse,
  matchesPoolFilter,
  poolPreviewSlots,
  quickEquipSlot,
  rowEquipSlots,
};
export type { PoolFilter, PreviewSlotContext };
