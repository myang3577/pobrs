import type { TimelessFinderCatalog } from "../../../../backend/types";
import type { TimelessNodeOption } from "../../../../backend/types/timeless";

/** The options of the finder that the search reads. */
interface FinderOptions {
  readonly jewelType: number;
  readonly conqueror: string;
  readonly socketId: number | undefined;
  /** Only the allocated passives count (`Filter Nodes`). */
  readonly allocatedOnly: boolean;
  /** Unallocated passives within this many points count too (`Node Distance`). */
  readonly nodeDistance: number;
  /** Allocated passives that a seed must not replace. */
  readonly protectedNodes: readonly number[];
}

const MILITANT_FAITH = 4;
const RECLAIMED_MALEVOLENCE = 11;
/** Jewel types that protect allocated passives from a change. */
const PROTECTING_TYPES: ReadonlySet<number> = new Set([MILITANT_FAITH, RECLAIMED_MALEVOLENCE]);
/** Node distances of the slider (`socketFilterAdditionalDistanceMAX`). */
const MIN_NODE_DISTANCE = 0;
const MAX_NODE_DISTANCE = 10;
const NO_NODES: readonly TimelessNodeOption[] = [];

/**
 * The passives that the jewel type can protect (`setAllocatedNodes`): the allocated notables in
 * the radius of the socket, or of the ascendancy for Reclaimed Malevolence.
 */
function protectable(
  catalog: TimelessFinderCatalog | undefined,
  options: FinderOptions,
): readonly TimelessNodeOption[] {
  if (!PROTECTING_TYPES.has(options.jewelType)) {
    return NO_NODES;
  }
  if (options.jewelType === RECLAIMED_MALEVOLENCE) {
    return catalog?.ascendancy_notables ?? NO_NODES;
  }
  const socket = catalog?.sockets.find((entry) => entry.node_id === options.socketId);
  return socket?.allocated_notables ?? NO_NODES;
}

export {
  MAX_NODE_DISTANCE,
  MILITANT_FAITH,
  MIN_NODE_DISTANCE,
  PROTECTING_TYPES,
  RECLAIMED_MALEVOLENCE,
  protectable,
};
export type { FinderOptions };
