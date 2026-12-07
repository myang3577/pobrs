// ReadonlySet is a built-in read-only collection; oxlint's parameter rule still flags it.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game, TreeJewelSocketView } from "../../../backend/types";
import { MAX_COMPARE_SLOTS, isInactiveWeaponSlot, isOptionalCompareSlot } from "../card/slot-diff";
import { abyssalSocketsByParent, parseAbyssalSocketSlot } from "../doll/abyssal-sockets";
import { compatibleSlotsForItem } from "../../../header/item-slots";
import { slotsForGame } from "../../../header/game-metadata";

const EMPTY_LENGTH = 0;
const FIRST = 0;
const NO_SLOTS: readonly string[] = [];
const NO_OCCUPIED: ReadonlySet<string> = new Set();
const ABYSS_JEWEL_BASE = /\bEye Jewel$/u;

interface PreviewSlotContext {
  readonly game?: Game | undefined;
  readonly occupiedSlots?: ReadonlySet<string> | undefined;
  readonly slots: readonly string[];
  /** Abyssal socket slots of the equipped gear. Abyss jewels compare against them. */
  readonly abyssalSlots?: readonly string[] | undefined;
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

/** Whether a pool item is an abyss jewel, which sockets into gear abyssal sockets. */
function isAbyssJewel(item: BuildItemView): boolean {
  return item.is_jewel && ABYSS_JEWEL_BASE.test(item.craft_state.base_name);
}

/** Slots shown by default: no inactive weapon set and no optional ring unless it is in use. */
function isShownCompareSlot(
  slot: string,
  occupied: ReadonlySet<string>,
  useSecondWeaponSet = false,
): boolean {
  const parent = parseAbyssalSocketSlot(slot)?.parent ?? slot;
  if (isInactiveWeaponSlot(parent, useSecondWeaponSet)) {
    return false;
  }
  return !isOptionalCompareSlot(parent, useSecondWeaponSet) || occupied.has(slot);
}

function previewCandidatesOf(item: BuildItemView, ctx: PreviewSlotContext): readonly string[] {
  if (isAbyssJewel(item)) {
    return ctx.abyssalSlots ?? NO_SLOTS;
  }
  if (item.is_jewel) {
    return NO_SLOTS;
  }
  return candidateSlotsOf(item, ctx);
}

/**
 * Slots to compare when hovering a pool item, like PoB's item tooltip: every shown slot that
 * accepts it except its own slot, empty slots first, capped at {@link MAX_COMPARE_SLOTS}.
 * Abyss jewels compare against the abyssal sockets of the equipped gear.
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
    (slot) => slot !== item.equipped_slot && isShownCompareSlot(slot, occupied, useSwap),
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
  slots: readonly string[],
  abyssalSlots: readonly string[],
): readonly string[] {
  if (isAbyssJewel(item)) {
    return abyssalSlots;
  }
  if (item.is_jewel) {
    return NO_SLOTS;
  }
  return item.compatible_slots.filter((slot) => slots.includes(slot));
}

/** Abyssal socket slots of the gear equipped in the active item set. */
function collectAbyssalSlots(game: Game, allItems: readonly BuildItemView[]): readonly string[] {
  const equipped = allItems.flatMap((item) => {
    if (item.equipped_slot === null) {
      return [];
    }
    return [{ raw: item.raw, slot: item.equipped_slot }];
  });
  return [...abyssalSocketsByParent(game, equipped).values()].flat();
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

/** Equipment slots available for `game` in the pool row selector. */
function poolSlotsForGame(game: Game): readonly string[] {
  return slotsForGame(game);
}

export {
  collectAbyssalSlots,
  collectEquippedTitles,
  collectOccupiedSlots,
  collectSocketedIds,
  isItemInUse,
  matchesPoolFilter,
  poolPreviewSlots,
  poolSlotsForGame,
  quickEquipSlot,
  rowEquipSlots,
};
export type { PoolFilter, PreviewSlotContext };
