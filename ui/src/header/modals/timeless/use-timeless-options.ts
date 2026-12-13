// Zero is a valid filter weight or count and array indexes start at zero.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

import type {
  IpcClient,
  SavedTimelessFinder,
  TimelessConquerorOption,
  TimelessFinderCatalog,
  TimelessJewelTypeOption,
  TimelessModFilter,
  TimelessSeedSearchRequest,
  TimelessSocketOption,
} from "../../../backend/types";
import type { SavedFinder, SavedLists } from "./saved/use-saved-finder";
import { changedSaved, savedConqueror, savedOptions } from "./saved/saved-finder";
import { leastScore, validFilter } from "./saved/search-list";
import type { FinderFilter } from "./saved/search-list";
import type { FinderOptions } from "./TimelessFinderOptions";
import { PROTECTING_TYPES } from "./TimelessNodeFilter";
import { useSavedFinder } from "./saved/use-saved-finder";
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
  /** The saved state of the finder (`<TimelessData>`). */
  readonly saved: SavedTimelessFinder;
  /** Saves `fields` of the finder state that the search does not read. */
  readonly save: (fields: Partial<SavedTimelessFinder>) => void;
  readonly setOptions: (patch: Partial<FinderOptions>) => void;
  readonly setFilters: (filters: readonly FinderFilter[]) => void;
  readonly setFallback: (jewelType: number, fallback: readonly FinderFilter[]) => void;
}

/** The filter of a search: `required` asks for a score of at least 0.001. */
function modFilter(filter: FinderFilter): TimelessModFilter {
  return { ...filter, min_weight: leastScore(filter.min_weight) };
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
  {
    fallback,
    filters,
    hiddenDesiredIds,
  }: Pick<SavedLists, "fallback" | "filters" | "hiddenDesiredIds">,
): TimelessSeedSearchRequest | undefined {
  if (
    options.socketId === undefined ||
    filters.length + fallback.length + hiddenDesiredIds.length === 0 ||
    !filters.every((filter) => validFilter(filter)) ||
    !fallback.every((filter) => validFilter(filter))
  ) {
    return undefined;
  }
  return {
    allocated_only: options.allocatedOnly,
    conqueror: options.conqueror,
    fallback_filters: fallback.map((filter) => modFilter(filter)),
    filters: filters.map((filter) => modFilter(filter)),
    jewel_type: options.jewelType,
    node_distance: options.nodeDistance,
    protected_nodes: protectedNodes(options),
    socket_node_id: options.socketId,
    unweighted_desired_ids: hiddenDesiredIds,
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

/** Whether the catalog is loaded and the conqueror has a lookup table. */
function canSearch(
  catalogState: Pick<FinderSelection, "error" | "pending">,
  conqueror: TimelessConquerorOption | undefined,
): boolean {
  return (
    !catalogState.pending && catalogState.error === undefined && conqueror?.lut_available === true
  );
}

/** The conqueror that the user picks, else the saved one, else the first. */
function pickedConqueror(
  jewel: TimelessJewelTypeOption | undefined,
  picks: FinderOptions,
  saved: SavedTimelessFinder,
): TimelessConquerorOption | undefined {
  return (
    jewel?.conquerors.find((entry) => entry.name === picks.conqueror) ??
    savedConqueror(jewel, saved) ??
    jewel?.conquerors[0]
  );
}

function useTimelessOptions(
  load: IpcClient["timelessFinderCatalog"],
  savedFinder: SavedFinder,
): FinderSelection {
  const [picks, setPicks] = useState(() => savedOptions(savedFinder.saved));
  const catalogState = useTimelessCatalog(picks.jewelType, load);
  const mods = catalogState.pending ? undefined : catalogState.catalog?.searchable_mods;
  const lists = useSavedFinder(savedFinder, picks.jewelType, mods ?? []);
  const jewel = catalogState.catalog?.jewel_types.find((entry) => entry.id === picks.jewelType);
  const conqueror = pickedConqueror(jewel, picks, lists.state);
  const socket = preferredSocket(catalogState.catalog?.sockets, picks.socketId);
  const options = { ...picks, conqueror: conqueror?.name ?? "", socketId: socket?.node_id };
  return {
    ...catalogState,
    conqueror,
    fallback: lists.fallback,
    filters: lists.filters,
    jewel,
    options,
    request: canSearch(catalogState, conqueror) ? searchRequest(options, lists) : undefined,
    save: lists.saveFields,
    saved: lists.state,
    setFallback: lists.setFallback,
    setFilters: lists.setFilters,
    setOptions: (patch) => {
      lists.save((current) => changedSaved(current, patch, { jewel, options }));
      if (patch.jewelType !== undefined) {
        setPicks({ ...picks, ...patch, conqueror: "", protectedNodes: [] });
        lists.resetRows();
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
