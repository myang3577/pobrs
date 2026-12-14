// Zero is a valid filter weight or count and array indexes start at zero.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  IpcClient,
  SavedTimelessFinder,
  TimelessConquerorOption,
  TimelessFinderCatalog,
  TimelessJewelTypeOption,
  TimelessModFilter,
  TimelessModOption,
  TimelessSeedSearchRequest,
  TimelessSocketOption,
} from "../../../../backend/types";
import type { SavedFinder, SavedLists } from "../saved/use-saved-finder";
import { changedSaved, savedConqueror, savedOptions } from "../saved/saved-finder";
import { hiddenDesiredIds, leastScore, searchListFilters, validFilter } from "../saved/search-list";
import type { FinderFilter } from "../saved/search-list";
import type { FinderOptions } from "./finder-options";
import { PROTECTING_TYPES } from "./finder-options";
import { useSavedFinder } from "../saved/use-saved-finder";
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
  readonly request: TimelessSeedSearchRequest | undefined;
  /** The saved state of the finder (`<TimelessData>`). */
  readonly saved: SavedTimelessFinder;
  /** Saves `fields` of the finder state that the search does not read. */
  readonly handleSave: (fields: Partial<SavedTimelessFinder>) => void;
  readonly setOptions: (patch: Partial<FinderOptions>) => void;
  /** The search lists and their edits. */
  readonly lists: Pick<SavedLists, "handleGenerated" | "lists" | "setList">;
  /** `Total Minimum Weight`. Upstream does not save it. */
  readonly totalMinimumWeight: number | undefined;
  readonly handleTotalMinimumWeight: (weight: number | undefined) => void;
  /** Empties both lists and the protected passives (`Reset`). */
  readonly reset: () => void;
}

/** The rows of the lists that the search reads. */
interface ListRows {
  readonly filters: readonly FinderFilter[];
  readonly fallback: readonly FinderFilter[];
  readonly hiddenDesiredIds: readonly string[];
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

function listRows(
  lists: SavedLists["lists"],
  mods: readonly TimelessModOption[],
  jewelType: number,
): ListRows {
  return {
    fallback: searchListFilters(lists.fallback, mods, jewelType),
    filters: searchListFilters(lists.desired, mods, jewelType),
    hiddenDesiredIds: hiddenDesiredIds(lists.desired, mods),
  };
}

function searchRequest(
  options: FinderOptions,
  { fallback, filters, hiddenDesiredIds: hidden }: ListRows,
  totalMinimumWeight: number | undefined,
): TimelessSeedSearchRequest | undefined {
  if (
    options.socketId === undefined ||
    filters.length + fallback.length + hidden.length === 0 ||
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
    total_minimum_weight: totalMinimumWeight,
    unweighted_desired_ids: hidden,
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

/** The request of the search, when the catalog is loaded and the lists have rows. */
function requestOf(
  catalogState: ReturnType<typeof useTimelessCatalog>,
  selection: Pick<FinderSelection, "conqueror" | "options" | "totalMinimumWeight">,
  lists: SavedLists["lists"],
): TimelessSeedSearchRequest | undefined {
  const { conqueror, options, totalMinimumWeight } = selection;
  if (!canSearch(catalogState, conqueror)) {
    return undefined;
  }
  const mods = catalogState.catalog?.searchable_mods ?? [];
  return searchRequest(options, listRows(lists, mods, options.jewelType), totalMinimumWeight);
}

function useTimelessOptions(
  load: IpcClient["timelessFinderCatalog"],
  savedFinder: SavedFinder,
): FinderSelection {
  const [picks, setPicks] = useState(() => savedOptions(savedFinder.saved));
  const [totalMinimumWeight, setTotalMinimumWeight] = useState<number>();
  const catalogState = useTimelessCatalog(picks.jewelType, load);
  const saved = useSavedFinder(savedFinder, picks.jewelType);
  const jewel = catalogState.catalog?.jewel_types.find((entry) => entry.id === picks.jewelType);
  const conqueror = pickedConqueror(jewel, picks, saved.state);
  const socket = preferredSocket(catalogState.catalog?.sockets, picks.socketId);
  const options = { ...picks, conqueror: conqueror?.name ?? "", socketId: socket?.node_id };
  return {
    ...catalogState,
    conqueror,
    handleSave: saved.saveFields,
    handleTotalMinimumWeight: setTotalMinimumWeight,
    jewel,
    lists: saved,
    options,
    request: requestOf(catalogState, { conqueror, options, totalMinimumWeight }, saved.lists),
    reset: () => {
      saved.saveFields({ search_list: "", search_list_fallback: "" });
      setPicks({ ...picks, protectedNodes: [] });
    },
    saved: saved.state,
    setOptions: (patch) => {
      saved.save((current) => changedSaved(current, patch, { jewel, options }));
      if (patch.jewelType !== undefined) {
        setPicks({ ...picks, ...patch, conqueror: "", protectedNodes: [] });
      } else if (patch.socketId === undefined) {
        setPicks({ ...picks, ...patch });
      } else {
        setPicks({ ...picks, ...patch, protectedNodes: [] });
      }
    },
    socket,
    totalMinimumWeight,
  };
}

export { useTimelessOptions };
export type { FinderSelection };
