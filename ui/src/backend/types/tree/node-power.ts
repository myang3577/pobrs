import type { AllocMode } from "./graph";

/** Stat that the anoint and instill finder compares. */
type PowerStat =
  | "dps"
  | "combined_dps"
  | "full_dps"
  | "life"
  | "es"
  | "ehp"
  | "physical_max_hit"
  | "lightning_max_hit"
  | "cold_max_hit"
  | "fire_max_hit"
  | "chaos_max_hit";

/**
 * What node power measures: the `Offence/Defence` entry of upstream `data.powerStatList`, or one
 * output stat such as `FullDPS` or `MinionLife`.
 */
type PowerMetric =
  | { readonly kind: "offence_defence" }
  | { readonly kind: "stat"; readonly stat: string };

/** One node power calculation. */
interface NodePowerRequest {
  readonly metric: PowerMetric;
  /** Largest path distance of an unallocated node that gets a power. `null` measures all. */
  readonly max_depth: number | null;
  readonly weapon_set: AllocMode;
}

/** Power of one node, or of one effect of a mastery (`CalcsTab:PowerBuilder`). */
interface NodePowerEntry {
  readonly node_id: number;
  /** Mastery effect that the entry measures. `null` for other nodes. */
  readonly mastery_effect: number | null;
  /** Whether the node is allocated. Its power is the change of removing it. */
  readonly allocated: boolean;
  /** Change of the stat from only this node, in the report scale. Offence of Offence/Defence. */
  readonly power: number;
  /** Defence of Offence/Defence. `null` for a stat. */
  readonly defence: number | null;
  /** Points of the path, or the nodes that depend on an allocated node. `null` without a path. */
  readonly points: number | null;
  /** Change of the stat from the whole path, per point. */
  readonly per_point: number;
  /** `power` in the number format of the stat. Empty for Offence/Defence. */
  readonly power_text: string;
  /** `per_point` in the number format of the stat. Empty for Offence/Defence. */
  readonly per_point_text: string;
}

/** Power of a notable or keystone that only cluster jewels grant (`clusterNodeMap`). */
interface ClusterNotablePower {
  /** Node ID of the template node, which the tree view does not show. */
  readonly node_id: number;
  readonly name: string;
  readonly kind: "keystone" | "notable";
  /** Stat lines of the node, for the tooltip of its row. */
  readonly stats: readonly string[];
  /** Change of the stat from allocating the node, in the report scale. */
  readonly power: number;
  /** `power` in the number format of the stat. */
  readonly power_text: string;
}

/** Node power of every node with a finite power. */
interface NodePowerResult {
  readonly request: NodePowerRequest;
  /** Whether a decrease of the stat is an improvement. */
  readonly lower_is_better: boolean;
  readonly entries: readonly NodePowerEntry[];
  /** Unallocated cluster notables, one for each name. Empty for Offence/Defence. */
  readonly clusters: readonly ClusterNotablePower[];
}

/** Stat change from anointing or instilling one passive tree notable. */
interface AnointRankEntry {
  readonly node_id: number;
  readonly name: string;
  readonly stats: readonly string[];
  readonly recipe: readonly string[];
  readonly delta: number;
  readonly relative_delta: number | null;
}

/** Ranking of direct-notable anoints or instills for one compared stat. */
interface AnointRankResult {
  readonly stat: PowerStat;
  readonly baseline_value: number;
  readonly current_anoint: string | null;
  readonly used_recipe_filter: boolean;
  readonly entries: readonly AnointRankEntry[];
}

/** Parameters for `rankAnoints`. */
interface RankAnointsInput {
  readonly stat: PowerStat;
  /** Zero-based number of the anoint that the candidates replace. */
  readonly anoint: number;
  readonly query?: string | null | undefined;
}

/** The node power and anoint ranking commands of the IPC client. */
interface NodePowerCommands {
  /** The power of each node: its own stat change, and that of its whole path per point. */
  computeNodePower: (request: NodePowerRequest) => Promise<NodePowerResult>;
  /** Ranks eligible direct-notable anoints or instills by stat delta. */
  rankAnoints: (input: RankAnointsInput) => Promise<AnointRankResult>;
}

export type {
  AnointRankEntry,
  AnointRankResult,
  ClusterNotablePower,
  NodePowerCommands,
  NodePowerEntry,
  NodePowerRequest,
  NodePowerResult,
  PowerMetric,
  PowerStat,
  RankAnointsInput,
};
