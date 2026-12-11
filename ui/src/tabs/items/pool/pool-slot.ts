// ReadonlySet is a built-in read-only collection; oxlint's parameter rule still flags it.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game, TreeJewelSocketView } from "../../../backend/types";
import { MAX_COMPARE_SLOTS, isInactiveWeaponSlot } from "../card/slot-diff";
import { gearSocketsByParent, parseGearSocketSlot } from "../doll/gear-sockets";
import { compatibleSlotsForItem } from "../../../header/item-slots";

const EMPTY_LENGTH = 0;
const FIRST = 0;
const NO_SLOTS: readonly string[] = [];
const NO_OCCUPIED: ReadonlySet<string> = new Set();
const ABYSS_JEWEL_BASE = /\bEye Jewel$/u;

interface PreviewSlotContext {
  readonly game?: Game | undefined;
  readonly occupiedSlots?: ReadonlySet<string> | undefined;
  readonly slots: readonly string[];
  /** Jewel sockets of the equipped gear. Jewels that fit compare against them. */
  readonly socketSlots?: readonly string[] | undefined;
  /** Whether Weapon Set II (`Swap`) is currently active. */
  readonly useSecondWeaponSet?: boolean | undefined;
}

function candidateSlotsOf(item: BuildItemView, ctx: PreviewSlotContext): readonly string[] {
  if (item.compatible_slots.length > EMPTY_LENGTH) {
    return item.compatible_slots.filter((slot) => ctx.slots.includes(slot));
  }
  if (ctx.game !== undefined) {
    return compatibleSlotsForItem({
      baseName: item.craft_state.base_name,
      game: ctx.game,
      isJewel: item.is_jewel,
      raw: item.raw,
    }).filter((slot) => ctx.slots.includes(slot));
  }
  return [];
}

/** Whether a pool item is a jewel that goes into the sockets of gear. */
function fitsGearSocket(item: BuildItemView, game: Game | undefined): boolean {
  if (!item.is_jewel) {
    return false;
  }
  if (game === "poe2") {
    return item.craft_state.rarity.toUpperCase() !== "UNIQUE";
  }
  return ABYSS_JEWEL_BASE.test(item.craft_state.base_name);
}

/** Whether `slot` is not of the inactive weapon set. */
function isShownCompareSlot(slot: string, useSecondWeaponSet: boolean): boolean {
  return !isInactiveWeaponSlot(parseGearSocketSlot(slot)?.parent ?? slot, useSecondWeaponSet);
}

function previewCandidatesOf(item: BuildItemView, ctx: PreviewSlotContext): readonly string[] {
  if (fitsGearSocket(item, ctx.game)) {
    return ctx.socketSlots ?? NO_SLOTS;
  }
  if (item.is_jewel) {
    return NO_SLOTS;
  }
  return candidateSlotsOf(item, ctx);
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
  const useSwap = ctx.useSecondWeaponSet ?? false;
  const shown = previewCandidatesOf(item, ctx).filter(
    (slot) => slot !== item.equipped_slot && isShownCompareSlot(slot, useSwap),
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

/** Slots that the row's `Equip to…` selector offers for a pool item. */
function rowEquipSlots(
  item: BuildItemView,
  game: Game,
  {
    slots,
    socketSlots,
  }: { readonly slots: readonly string[]; readonly socketSlots: readonly string[] },
): readonly string[] {
  if (fitsGearSocket(item, game)) {
    return socketSlots;
  }
  if (item.is_jewel) {
    return NO_SLOTS;
  }
  return item.compatible_slots.filter((slot) => slots.includes(slot));
}

/** Jewel sockets of the gear equipped in the usable `slots` of the active item set. */
function collectSocketSlots(
  game: Game,
  slots: readonly string[],
  allItems: readonly BuildItemView[],
): readonly string[] {
  const equipped = allItems.flatMap((item) => {
    if (item.equipped_slot === null) {
      return [];
    }
    return [{ raw: item.raw, slot: item.equipped_slot }];
  });
  const sockets = gearSocketsByParent(game, equipped);
  return slots.flatMap((slot) => sockets.get(slot) ?? NO_SLOTS);
}

/** Titles of the equipped items by slot, for `(replacing …)` diff headings. */
function collectEquippedTitles(allItems: readonly BuildItemView[]): ReadonlyMap<string, string> {
  const titles = new Map<string, string>();
  for (const item of allItems) {
    if (item.equipped_slot !== null) {
      titles.set(item.equipped_slot, item.title);
    }
  }
  return titles;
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
  collectSocketSlots,
  collectEquippedTitles,
  collectOccupiedSlots,
  collectSocketedIds,
  isItemInUse,
  matchesPoolFilter,
  poolPreviewSlots,
  quickEquipSlot,
  rowEquipSlots,
};
export type { PoolFilter, PreviewSlotContext };
