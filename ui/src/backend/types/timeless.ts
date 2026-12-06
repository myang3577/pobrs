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
}

interface TimelessModFilter {
  readonly mod_id: string;
  readonly weight?: number;
  readonly min_count?: number;
}

interface TimelessSeedSearchRequest {
  readonly jewel_type: number;
  readonly socket_node_id: number;
  readonly conqueror?: string | null;
  readonly filters: readonly TimelessModFilter[];
  readonly allocated_only?: boolean;
  readonly max_results?: number;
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
  readonly replace_existing?: boolean;
}

interface TimelessCommands {
  timelessFinderCatalog: (jewelType: number) => Promise<TimelessFinderCatalog>;
  findTimelessSeeds: (request: TimelessSeedSearchRequest) => Promise<TimelessSeedSearchResult>;
  applyTimelessSeed: (request: ApplyTimelessSeedRequest) => Promise<BuildView>;
}

export type {
  ApplyTimelessSeedRequest,
  TimelessCommands,
  TimelessConquerorOption,
  TimelessFinderCatalog,
  TimelessJewelTypeOption,
  TimelessMatchedNode,
  TimelessModFilter,
  TimelessModOption,
  TimelessSeedMatch,
  TimelessSeedSearchRequest,
  TimelessSeedSearchResult,
  TimelessSocketOption,
};
