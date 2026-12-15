// ReadonlySet is a built-in read-only collection; oxlint's parameter rule still flags it.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  BuildItemView,
  Game,
  NamedSetSummary,
  TreeJewelSocketView,
} from "../../../backend/types";
import { MAX_COMPARE_SLOTS, isInactiveWeaponSlot } from "../card/slot-diff";
import type { SetNames } from "./list/set-names";
import { parseGearSocketSlot } from "../slots/gear-sockets";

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

/**
 * Slots to compare when hovering a pool item, like PoB's item tooltip: every shown slot that
 * accepts it except its own slot, empty slots first, capped at {@link MAX_COMPARE_SLOTS}.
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
  const shown = item.compatible_slots.filter(
    (slot) =>
      ctx.slots.includes(slot) &&
      slot !== item.equipped_slot &&
      isShownCompareSlot(slot, weaponSet),
  );
  const empty = shown.filter((slot) => !occupied.has(slot));
  const filled = shown.filter((slot) => occupied.has(slot));
  return [...empty, ...filled].slice(FIRST, MAX_COMPARE_SLOTS);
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

/** Whether a build item is referenced by any item set or tree spec jewel socket. */
function isItemInUse(item: BuildItemView, socketedIds: ReadonlySet<number>): boolean {
  return (
    item.equipped_slot !== null ||
    item.used_in_sets.length > EMPTY_LENGTH ||
    (item.used_in_specs?.length ?? EMPTY_LENGTH) > EMPTY_LENGTH ||
    socketedIds.has(item.id)
  );
}

/**
 * IDs of the items that no item set uses and no tree jewel socket holds, like PoB's `Del Unused`.
 */
function unusedItemIds(
  items: readonly BuildItemView[],
  socketedIds: ReadonlySet<number>,
): readonly number[] {
  return items.filter((item) => !isItemInUse(item, socketedIds)).map((item) => item.id);
}

function titleOf(list: readonly NamedSetSummary[], id: number): string {
  return list.find((entry) => entry.id === id)?.title ?? "Default";
}

function otherUsageSuffix(item: BuildItemView, sets: SetNames): string | undefined {
  const otherSpec = (item.used_in_specs ?? []).find((id) => id !== sets.active_spec);
  if (otherSpec !== undefined) {
    return `(Used in '${titleOf(sets.tree_specs, otherSpec)}')`;
  }
  const otherSet = item.used_in_sets.find((id) => id !== sets.active_item_set);
  if (otherSet !== undefined) {
    return `(Used in '${titleOf(sets.item_sets, otherSet)}')`;
  }
  return undefined;
}

/**
 * Upstream row suffix (`ItemListControl.lua:251-265`):
 * - active in the current item set or active tree spec -> `undefined`
 * - used only in another tree spec or item set -> `(Used in '<name>')`
 * - unused anywhere -> `(Unused)`
 */
function usageSuffixOf(
  item: BuildItemView,
  sets: SetNames,
  socketedIds: ReadonlySet<number>,
): string | undefined {
  if (
    item.equipped_slot !== null ||
    socketedIds.has(item.id) ||
    item.used_in_sets.includes(sets.active_item_set) ||
    (item.used_in_specs ?? []).includes(sets.active_spec)
  ) {
    return undefined;
  }
  return otherUsageSuffix(item, sets) ?? "(Unused)";
}

interface DeleteConfirmContext {
  readonly game: Game;
  readonly sets: SetNames;
}

/** Upstream label of a gear socket that the slot list does not show (`FindEquippedAbyssJewel`). */
function gearSocketLabel(game: Game): string {
  if (game === "poe1") {
    return "an Abyssal Socket";
  }
  return "a Socket";
}

function inSetSuffix(setId: number | null, sets: SetNames): string {
  if (setId === null) {
    return "";
  }
  return ` in set '${titleOf(sets.item_sets, setId)}'`;
}

/** A jewel that only an inactive gear socket of another item set holds. */
function hiddenSocketLocation(item: BuildItemView, ctx: DeleteConfirmContext): string | undefined {
  const [setId] = item.used_in_sets;
  if (
    !item.is_jewel ||
    setId === undefined ||
    item.used_in_sets.includes(ctx.sets.active_item_set)
  ) {
    return undefined;
  }
  return `${gearSocketLabel(ctx.game)}${inSetSuffix(setId, ctx.sets)}`;
}

/** A jewel that only the passive tree of another tree spec holds. */
function otherTreeLocation(item: BuildItemView, sets: SetNames): string | undefined {
  const specs = item.used_in_specs ?? [];
  const [specId] = specs;
  if (specId === undefined || specs.includes(sets.active_spec)) {
    return undefined;
  }
  return `passive tree '${titleOf(sets.tree_specs, specId)}'`;
}

function equippedLocation(item: BuildItemView, ctx: DeleteConfirmContext): string | undefined {
  const equipped = item.first_equipped;
  if (equipped !== null) {
    return `${equipped.label}${inSetSuffix(equipped.item_set, ctx.sets)}`;
  }
  return hiddenSocketLocation(item, ctx) ?? otherTreeLocation(item, ctx.sets);
}

/**
 * Upstream confirmation message (`ItemListControl.lua:345-383`) when deleting an equipped or
 * socketed item, or `undefined` when the item is unused and deletes immediately.
 */
function deleteConfirmMessage(item: BuildItemView, ctx: DeleteConfirmContext): string | undefined {
  const location = equippedLocation(item, ctx);
  if (location === undefined) {
    return undefined;
  }
  return `${item.name} is currently equipped in ${location}.\nAre you sure you want to delete it?`;
}

export {
  collectSocketedIds,
  deleteConfirmMessage,
  isItemInUse,
  poolPreviewSlots,
  unusedItemIds,
  usageSuffixOf,
};
