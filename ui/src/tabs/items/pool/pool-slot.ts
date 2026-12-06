// ReadonlySet is a built-in read-only collection; oxlint's parameter rule still flags it.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildItemView, Game, TreeJewelSocketView } from "../../../backend/types";
import { compatibleSlotsForItem } from "../../../header/item-slots";
import { slotsForGame } from "../../../header/game-metadata";

const EMPTY_LENGTH = 0;
const FIRST_SLOT = 0;

interface PreviewSlotContext {
  readonly game?: Game | undefined;
  readonly occupiedSlots?: ReadonlySet<string> | undefined;
  readonly slots: readonly string[];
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

function preferredSlotOf(
  compatible: readonly string[],
  occupiedSlots?: ReadonlySet<string>,
): string | undefined {
  const primary = compatible.filter((slot) => !slot.endsWith(" Swap"));
  let pool = compatible;
  if (primary.length > EMPTY_LENGTH) {
    pool = primary;
  }
  if (occupiedSlots !== undefined) {
    const freeSlot = pool.find((slot) => !occupiedSlots.has(slot));
    if (freeSlot !== undefined) {
      return freeSlot;
    }
  }
  return pool[FIRST_SLOT];
}

/** Infers an equipment slot for hovering a non-jewel pool item to compute stat-diff previews. */
function inferPoolPreviewSlot(
  item: BuildItemView | undefined,
  ctx: PreviewSlotContext,
): string | undefined {
  if (item === undefined || item.is_jewel) {
    return undefined;
  }
  const compatible = candidateSlotsOf(item, ctx);
  if (compatible.length === EMPTY_LENGTH) {
    return undefined;
  }
  if (item.equipped_slot !== null && compatible.includes(item.equipped_slot)) {
    return undefined;
  }
  return preferredSlotOf(compatible, ctx.occupiedSlots);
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

/** Whether a build item is referenced by any item set or tree jewel socket. */
function isItemInUse(item: BuildItemView, socketedIds: ReadonlySet<number>): boolean {
  return item.used_in_sets.length > EMPTY_LENGTH || socketedIds.has(item.id);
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
  collectOccupiedSlots,
  collectSocketedIds,
  inferPoolPreviewSlot,
  isItemInUse,
  matchesPoolFilter,
  poolSlotsForGame,
};
export type { PoolFilter };
