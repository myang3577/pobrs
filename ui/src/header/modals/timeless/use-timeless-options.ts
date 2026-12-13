// Zero is a valid filter weight or count and array indexes start at zero.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

import type {
  IpcClient,
  SavedTimelessFinder,
  TimelessConquerorOption,
  TimelessFinderCatalog,
  TimelessJewelTypeOption,
  TimelessSeedSearchRequest,
  TimelessSocketOption,
} from "../../../backend/types";
import { changedSaved, savedConqueror, savedOptions } from "./saved/saved-finder";
import type { FinderFilter } from "./TimelessFilters";
import type { FinderOptions } from "./TimelessFinderOptions";
import { PROTECTING_TYPES } from "./TimelessNodeFilter";
import { useState } from "react";
import { useTimelessCatalog } from "./use-timeless-catalog";

interface FinderSelection {
  readonly options: FinderOptions;
  readonly catalog: TimelessFinderCatalog | undefined;
  readonly jewel: TimelessJewelTypeOption | undefined;
  readonly conqueror: TimelessConquerorOption | undefined;
  readonly socket: TimelessSocketOption | undefined;
  readonly pending: boolean;
  readonly error: string | undefined;
  readonly filters: readonly FinderFilter[];
  /** The fallback weights of the selected jewel type. */
  readonly fallback: readonly FinderFilter[];
  readonly request: TimelessSeedSearchRequest | undefined;
  readonly setOptions: (patch: Partial<FinderOptions>) => void;
  readonly setFilters: (filters: readonly FinderFilter[]) => void;
  readonly setFallback: (jewelType: number, fallback: readonly FinderFilter[]) => void;
}

/** Fallback weights and the jewel type that they belong to. */
interface FallbackList {
  readonly jewelType: number;
  readonly filters: readonly FinderFilter[];
}

function validFilter({ min_count, second_weight, weight }: FinderFilter): boolean {
  return (
    Number.isSafeInteger(min_count) &&
    min_count >= 0 &&
    [weight, second_weight].every((each) => Number.isFinite(each) && each >= 0)
  );
}

/** A fallback weight can be negative: a generated weight of a passive that lowers the stat. */
function validFallback({ min_count, second_weight, weight }: FinderFilter): boolean {
  return (
    Number.isSafeInteger(min_count) &&
    min_count >= 0 &&
    [weight, second_weight].every((each) => Number.isFinite(each))
  );
}

/** The protected passives that the request sends: only with Filter Nodes, as upstream. */
function protectedNodes(options: FinderOptions): readonly number[] {
  if (!options.allocatedOnly || !PROTECTING_TYPES.has(options.jewelType)) {
    return [];
  }
  return options.protectedNodes;
}

function searchRequest(
  options: FinderOptions,
  filters: readonly FinderFilter[],
  fallback: readonly FinderFilter[],
): TimelessSeedSearchRequest | undefined {
  if (
    options.socketId === undefined ||
    filters.length + fallback.length === 0 ||
    !filters.every((filter) => validFilter(filter)) ||
    !fallback.every((filter) => validFallback(filter))
  ) {
    return undefined;
  }
  return {
    allocated_only: options.allocatedOnly,
    conqueror: options.conqueror,
    fallback_filters: fallback,
    filters,
    jewel_type: options.jewelType,
    node_distance: options.nodeDistance,
    protected_nodes: protectedNodes(options),
    socket_node_id: options.socketId,
  };
}

function preferredSocket(
  sockets: TimelessFinderCatalog["sockets"] | undefined,
  selected: number | undefined,
): TimelessSocketOption | undefined {
  return (
    sockets?.find((entry) => entry.node_id === selected) ??
    sockets?.find((entry) => entry.allocated) ??
    sockets?.[0]
  );
}

/** The fallback weights of `jewelType`. A list of another jewel type is not shown. */
function useFallbackList(jewelType: number): Pick<FinderSelection, "fallback" | "setFallback"> {
  const [list, setList] = useState<FallbackList>();
  return {
    fallback: list?.jewelType === jewelType ? list.filters : [],
    setFallback: (type, filters) => {
      setList({ filters, jewelType: type });
    },
  };
}

/** Whether the catalog is loaded and the conqueror has a lookup table. */
function canSearch(
  catalogState: Pick<FinderSelection, "error" | "pending">,
  conqueror: TimelessConquerorOption | undefined,
): boolean {
  return (
    !catalogState.pending && catalogState.error === undefined && conqueror?.lut_available === true
  );
}

/** The saved state of the finder, and the save of a change by the user. */
interface SavedFinder {
  readonly saved: SavedTimelessFinder;
  readonly onSave: (state: SavedTimelessFinder) => void;
}

function useTimelessOptions(
  load: IpcClient["timelessFinderCatalog"],
  { onSave, saved }: SavedFinder,
): FinderSelection {
  const [picks, setPicks] = useState(() => savedOptions(saved));
  const [state, setState] = useState(saved);
  const [filters, setFilters] = useState<readonly FinderFilter[]>([]);
  const { fallback, setFallback } = useFallbackList(picks.jewelType);
  const catalogState = useTimelessCatalog(picks.jewelType, load);
  const jewel = catalogState.catalog?.jewel_types.find((entry) => entry.id === picks.jewelType);
  const conqueror =
    jewel?.conquerors.find((entry) => entry.name === picks.conqueror) ??
    savedConqueror(jewel, state) ??
    jewel?.conquerors[0];
  const socket = preferredSocket(catalogState.catalog?.sockets, picks.socketId);
  const options = { ...picks, conqueror: conqueror?.name ?? "", socketId: socket?.node_id };
  return {
    ...catalogState,
    conqueror,
    fallback,
    filters,
    jewel,
    options,
    request: canSearch(catalogState, conqueror)
      ? searchRequest(options, filters, fallback)
      : undefined,
    setFallback,
    setFilters,
    setOptions: (patch) => {
      const next = changedSaved(state, patch, { jewel, options });
      setState(next);
      onSave(next);
      if (patch.jewelType !== undefined) {
        setPicks({ ...picks, ...patch, conqueror: "", protectedNodes: [] });
        setFilters([]);
      } else if (patch.socketId === undefined) {
        setPicks({ ...picks, ...patch });
      } else {
        setPicks({ ...picks, ...patch, protectedNodes: [] });
      }
    },
    socket,
  };
}

export { useTimelessOptions };
