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
  /**
   * Least score of the matches of the filter (`Minimum Node Weight`). Seeds with a lower score are
   * left out. 0 is no least score.
   */
  readonly min_weight: number;
}

interface TimelessSeedSearchRequest {
  readonly jewel_type: number;
  readonly socket_node_id: number;
  readonly conqueror: string;
  readonly filters: readonly TimelessModFilter[];
  /** Saved desired IDs without a scoring filter. They still suppress fallback weights. */
  readonly unweighted_desired_ids: readonly string[];
  /** Weights of the Legion passives that the desired list leaves out. */
  readonly fallback_filters: readonly TimelessModFilter[];
  /** Only the allocated passives count (`Filter Nodes`). */
  readonly allocated_only: boolean;
  /** With `allocated_only`, unallocated passives within this many points count too (0 to 10). */
  readonly node_distance: number;
  /** Allocated passives that a seed must not replace (Militant Faith, Reclaimed Malevolence). */
  readonly protected_nodes: readonly number[];
  /** Least total score of a seed (`Total Minimum Weight`). Absent keeps every seed that scores. */
  readonly total_minimum_weight?: number | undefined;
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
  /** Whether the jewel goes into the socket when the tree allocates it (`Socket Jewel`). */
  readonly socket_jewel: boolean;
  /** Militant Faith Devotion dropdown positions, 1 to 17. 1 means Any. */
  readonly devotion_variants: readonly [number, number];
}

interface TimelessCommands {
  timelessFinderCatalog: (jewelType: number) => Promise<TimelessFinderCatalog>;
  findTimelessSeeds: (request: TimelessSeedSearchRequest) => Promise<TimelessSeedSearchResult>;
  timelessFallbackWeights: (
    request: TimelessFallbackWeightsRequest,
  ) => Promise<readonly TimelessModFilter[]>;
  applyTimelessSeed: (request: ApplyTimelessSeedRequest) => Promise<BuildView>;
}

/** The state of the timeless jewel seed finder that a save writes (`<TimelessData>`). */
interface SavedTimelessFinder {
  /** Jewel type, 1 to 11. Absent until the finder opens. */
  readonly jewel_type?: number | undefined;
  /** Conqueror in the list of the jewel type, from 1. For jewel types 1 to 6, 1 is `Any`. */
  readonly conqueror?: number | undefined;
  /** The first Devotion modifier of Militant Faith, from 1. */
  readonly devotion_variant1: number;
  /** The second Devotion modifier of Militant Faith, from 1. */
  readonly devotion_variant2: number;
  /** Jewel socket node. -1 is all sockets. */
  readonly socket?: number | undefined;
  /** Power stat of the fallback weights, from 1. */
  readonly fallback_weight_mode?: number | undefined;
  /** Whether only allocated passives count (`Filter Nodes`). */
  readonly socket_filter: boolean;
  /** Whether a result sockets the jewel. */
  readonly socket_allocate: boolean;
  /** Unallocated passives within this many points count too (`Node Distance`). */
  readonly socket_filter_distance: number;
  /** Desired Legion passives, one per line: `id, weight, second weight, minimum weight`. */
  readonly search_list?: string | undefined;
  /** Fallback Legion passives in the format of `search_list`. */
  readonly search_list_fallback?: string | undefined;
}

export type {
  ApplyTimelessSeedRequest,
  SavedTimelessFinder,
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
