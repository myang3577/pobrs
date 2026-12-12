// Zero is a valid filter weight or count and array indexes start at zero.
/* oxlint-disable eslint/no-magic-numbers, eslint/no-ternary */

import type {
  IpcClient,
  TimelessConquerorOption,
  TimelessFinderCatalog,
  TimelessJewelTypeOption,
  TimelessSeedSearchRequest,
  TimelessSocketOption,
} from "../../../backend/types";
import type { FinderFilter } from "./TimelessFilters";
import type { FinderOptions } from "./TimelessFinderOptions";
import { PROTECTING_TYPES } from "./TimelessNodeFilter";
import { useState } from "react";
import { useTimelessCatalog } from "./use-timeless-catalog";

const INITIAL_OPTIONS: FinderOptions = {
  allocatedOnly: false,
  conqueror: "",
  jewelType: 1,
  nodeDistance: 0,
  protectedNodes: [],
  socketId: undefined,
};

interface FinderSelection {
  readonly options: FinderOptions;
  readonly catalog: TimelessFinderCatalog | undefined;
  readonly jewel: TimelessJewelTypeOption | undefined;
  readonly conqueror: TimelessConquerorOption | undefined;
  readonly socket: TimelessSocketOption | undefined;
  readonly pending: boolean;
  readonly error: string | undefined;
  readonly filters: readonly FinderFilter[];
  readonly request: TimelessSeedSearchRequest | undefined;
  readonly setOptions: (patch: Partial<FinderOptions>) => void;
  readonly setFilters: (filters: readonly FinderFilter[]) => void;
}

function validFilter({ min_count, weight }: FinderFilter): boolean {
  return (
    Number.isSafeInteger(min_count) && min_count >= 0 && Number.isFinite(weight) && weight >= 0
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
): TimelessSeedSearchRequest | undefined {
  if (
    options.socketId === undefined ||
    filters.length === 0 ||
    !filters.every((filter) => validFilter(filter))
  ) {
    return undefined;
  }
  return {
    allocated_only: options.allocatedOnly,
    conqueror: options.conqueror,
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

function useTimelessOptions(load: IpcClient["timelessFinderCatalog"]): FinderSelection {
  const [picks, setPicks] = useState(INITIAL_OPTIONS);
  const [filters, setFilters] = useState<readonly FinderFilter[]>([]);
  const catalogState = useTimelessCatalog(picks.jewelType, load);
  const { catalog, error, pending } = catalogState;
  const jewel = catalog?.jewel_types.find((entry) => entry.id === picks.jewelType);
  const conqueror =
    jewel?.conquerors.find((entry) => entry.name === picks.conqueror) ?? jewel?.conquerors[0];
  const socket = preferredSocket(catalog?.sockets, picks.socketId);
  const options = { ...picks, conqueror: conqueror?.name ?? "", socketId: socket?.node_id };
  const searchable = !pending && error === undefined && conqueror?.lut_available === true;
  return {
    ...catalogState,
    conqueror,
    filters,
    jewel,
    options,
    request: searchable ? searchRequest(options, filters) : undefined,
    setFilters,
    setOptions: (patch) => {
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
