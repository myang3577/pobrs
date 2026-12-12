import type { BuildView } from "./index";

/** Conqueror variant and its lookup table availability. */
interface TimelessConquerorOption {
  readonly name: string;
  readonly keystone: string | null;
  readonly variant_text: string;
  readonly lut_available: boolean;
}

interface TimelessJewelTypeOption {
  readonly id: number;
  readonly name: string;
  readonly item_name: string;
  readonly seed_min: number;
  readonly seed_max: number;
  readonly seed_step: number;
  readonly conquerors: readonly TimelessConquerorOption[];
}

interface TimelessSocketOption {
  readonly node_id: number;
  readonly label: string;
  readonly allocated: boolean;
  readonly notables_in_radius: number;
  readonly allocated_notables_in_radius: number;
  readonly current_jewel: string | null;
  /** Allocated notables in the Large radius, by name. Militant Faith can protect them. */
  readonly allocated_notables: readonly TimelessNodeOption[];
}

/** A passive that the finder can protect. */
interface TimelessNodeOption {
  readonly node_id: number;
  readonly name: string;
}

interface TimelessModOption {
  readonly id: string;
  readonly name: string;
  readonly stat_lines: readonly string[];
  readonly is_replacement: boolean;
}

interface TimelessFinderCatalog {
  readonly jewel_types: readonly TimelessJewelTypeOption[];
  readonly sockets: readonly TimelessSocketOption[];
  readonly searchable_mods: readonly TimelessModOption[];
  /** Allocated notables of the active ascendancy. Reclaimed Malevolence can protect them. */
  readonly ascendancy_notables: readonly TimelessNodeOption[];
}

interface TimelessModFilter {
  readonly mod_id: string;
  /** Score of each match, or of each point of the first roll for jewels that roll stats. */
  readonly weight: number;
  /** Score of each point of the second roll (`nodeWeight2`). Jewels with fixed stats ignore it. */
  readonly second_weight: number;
  readonly min_count: number;
}

interface TimelessSeedSearchRequest {
  readonly jewel_type: number;
  readonly socket_node_id: number;
  readonly conqueror: string;
  readonly filters: readonly TimelessModFilter[];
  /** Weights of the Legion passives that `filters` leaves out (`Fallback Nodes`). */
  readonly fallback_filters: readonly TimelessModFilter[];
  /** Only the allocated passives count (`Filter Nodes`). */
  readonly allocated_only: boolean;
  /** With `allocated_only`, unallocated passives within this many points count too (0 to 10). */
  readonly node_distance: number;
  /** Allocated passives that a seed must not replace (Militant Faith, Reclaimed Malevolence). */
  readonly protected_nodes: readonly number[];
}

/** Fallback weights of a jewel type with fixed values (2 to 6) for one power stat. */
interface TimelessFallbackWeightsRequest {
  readonly jewel_type: number;
  /** Power stat, for example `Life`. */
  readonly stat: string;
}

interface TimelessMatchedNode {
  readonly node_id: number;
  readonly original_name: string;
  readonly allocated: boolean;
  readonly mod_id: string;
  readonly mod_name: string;
  readonly stat_lines: readonly string[];
  readonly is_replacement: boolean;
  readonly weight: number;
}

interface TimelessSeedMatch {
  readonly seed: number;
  readonly total_score: number;
  readonly matched_count: number;
  readonly matches: readonly TimelessMatchedNode[];
}

interface TimelessSeedSearchResult {
  readonly jewel_type: number;
  readonly socket_node_id: number;
  readonly seeds_scanned: number;
  readonly total_matches: number;
  readonly results: readonly TimelessSeedMatch[];
}

interface ApplyTimelessSeedRequest {
  readonly jewel_type: number;
  readonly socket_node_id: number;
  readonly seed: number;
  readonly conqueror: string;
  readonly replace_existing: boolean;
}

interface TimelessCommands {
  timelessFinderCatalog: (jewelType: number) => Promise<TimelessFinderCatalog>;
  findTimelessSeeds: (request: TimelessSeedSearchRequest) => Promise<TimelessSeedSearchResult>;
  timelessFallbackWeights: (
    request: TimelessFallbackWeightsRequest,
  ) => Promise<readonly TimelessModFilter[]>;
  applyTimelessSeed: (request: ApplyTimelessSeedRequest) => Promise<BuildView>;
}

export type {
  ApplyTimelessSeedRequest,
  TimelessCommands,
  TimelessConquerorOption,
  TimelessFallbackWeightsRequest,
  TimelessFinderCatalog,
  TimelessJewelTypeOption,
  TimelessMatchedNode,
  TimelessModFilter,
  TimelessModOption,
  TimelessNodeOption,
  TimelessSeedMatch,
  TimelessSeedSearchRequest,
  TimelessSeedSearchResult,
  TimelessSocketOption,
};
