import type {
  SavedTimelessFinder,
  TimelessConquerorOption,
  TimelessJewelTypeOption,
} from "../../../../backend/types";
import type { FinderOptions } from "../options/finder-options";

/** Upstream's first jewel type, conqueror, and the `Any` conqueror of jewel types 1 to 6. */
const FIRST = 1;
const LAST_JEWEL_TYPE = 11;
/** Highest jewel type whose conqueror list starts with `Any` (`conquerorTypes`, `TreeTab.lua`). */
const LAST_TYPE_WITH_ANY = 6;
/** The first conqueror after `Any`. */
const FIRST_AFTER_ANY = 2;
const ALL_SOCKETS = -1;
const NOT_FOUND = -1;
const MIN_NODE_DISTANCE = 0;
const MAX_NODE_DISTANCE = 10;

/** The jewel type and the options when the user changes an option. */
interface ChangeContext {
  readonly jewel: TimelessJewelTypeOption | undefined;
  readonly options: FinderOptions;
}

/** The ID of the first conqueror of the list of a jewel type. */
function firstConquerorId(jewelType: number): number {
  if (jewelType <= LAST_TYPE_WITH_ANY) {
    return FIRST_AFTER_ANY;
  }
  return FIRST;
}

function savedJewelType(saved: SavedTimelessFinder): number {
  const jewelType = saved.jewel_type ?? FIRST;
  if (Number.isInteger(jewelType) && jewelType >= FIRST && jewelType <= LAST_JEWEL_TYPE) {
    return jewelType;
  }
  return FIRST;
}

function savedSocket(saved: SavedTimelessFinder): number | undefined {
  if (saved.socket === ALL_SOCKETS) {
    return undefined;
  }
  return saved.socket;
}

/** The finder options of a saved state. `Any` conqueror and all sockets use the defaults. */
function savedOptions(saved: SavedTimelessFinder): FinderOptions {
  const distance = Math.trunc(saved.socket_filter_distance);
  return {
    allocatedOnly: saved.socket_filter,
    conqueror: "",
    jewelType: savedJewelType(saved),
    nodeDistance: Math.min(Math.max(distance, MIN_NODE_DISTANCE), MAX_NODE_DISTANCE),
    protectedNodes: [],
    socketId: savedSocket(saved),
  };
}

/** The saved conqueror of `jewel`, or `undefined` for `Any` and for no choice. */
function savedConqueror(
  jewel: TimelessJewelTypeOption | undefined,
  saved: SavedTimelessFinder,
): TimelessConquerorOption | undefined {
  if (jewel === undefined || saved.conqueror === undefined || saved.jewel_type !== jewel.id) {
    return undefined;
  }
  return jewel.conquerors[saved.conqueror - firstConquerorId(jewel.id)];
}

/** The ID of the conqueror `name` that the user picks. */
function pickedConqueror(
  name: string | undefined,
  { jewel, options }: ChangeContext,
): number | undefined {
  const index = jewel?.conquerors.findIndex((entry) => entry.name === name) ?? NOT_FOUND;
  if (index === NOT_FOUND) {
    return undefined;
  }
  return firstConquerorId(options.jewelType) + index;
}

/**
 * The saved state with `fields`. Upstream sets the jewel type, `Any` conqueror, and all sockets
 * when the finder opens; `pobrs` writes them with the first change.
 */
function savedWith(
  saved: SavedTimelessFinder,
  fields: Partial<SavedTimelessFinder>,
  jewelType: number,
): SavedTimelessFinder {
  return {
    ...saved,
    conqueror: saved.conqueror ?? FIRST,
    jewel_type: jewelType,
    socket: saved.socket ?? ALL_SOCKETS,
    ...fields,
  };
}

/**
 * The saved state after the user changes `patch` of the options. A new jewel type clears the
 * search lists and selects the first conqueror.
 */
function changedSaved(
  saved: SavedTimelessFinder,
  patch: Partial<FinderOptions>,
  context: ChangeContext,
): SavedTimelessFinder {
  const next = savedWith(saved, {}, context.options.jewelType);
  if (patch.jewelType !== undefined && patch.jewelType !== saved.jewel_type) {
    return {
      ...next,
      conqueror: FIRST,
      jewel_type: patch.jewelType,
      search_list: "",
      search_list_fallback: "",
    };
  }
  return {
    ...next,
    conqueror: pickedConqueror(patch.conqueror, context) ?? next.conqueror,
    socket: patch.socketId ?? next.socket,
    socket_filter: patch.allocatedOnly ?? next.socket_filter,
    socket_filter_distance: patch.nodeDistance ?? next.socket_filter_distance,
  };
}

export { changedSaved, savedConqueror, savedOptions, savedWith };
