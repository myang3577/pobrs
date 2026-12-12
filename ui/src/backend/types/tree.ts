// Tauri payloads serialize Rust Option::None as JSON null.

import type { BuildView, NodeDiffPreview } from "./index";

type TreeNodeKind = "normal" | "notable" | "keystone" | "mastery" | "socket" | "start";

/**
 * A choice that a node offers: the attribute that a `PoE` 2 node gives, the class of a `PoE` 1
 * class start, or a `PoE` 1 tattoo of one of the groups of the tree.
 */
type NodeChoice =
  | { readonly kind: "attribute" }
  | { readonly class_name: string; readonly kind: "class" }
  | { readonly group: number; readonly kind: "tattoo" };

/** An ascendancy of a class, or a `PoE` 1 bloodline. */
type AscendancyView = {
  /** The `ascendancy_name` of its nodes. */
  readonly node_name: string;
  readonly name: string;
} & (
  | { readonly kind: "class"; readonly class_name: string }
  | {
      readonly kind: "bloodline";
      /** Secondary ascendancy ID. */
      readonly id: number;
      /** Whether players cannot get it any more. */
      readonly legacy: boolean;
    }
);

/** A `PoE` 1 tattoo or runegraft. */
interface TattooView {
  readonly name: string;
  readonly stats: readonly string[];
  /** Whether players cannot get it any more. */
  readonly legacy: boolean;
}

/** A mastery effect offered by a mastery passive node. */
interface MasteryEffectView {
  readonly id: number;
  readonly stats: readonly string[];
}

interface TreeNodeView {
  readonly id: number;
  readonly name: string;
  readonly x: number;
  readonly y: number;
  readonly kind: TreeNodeKind;
  /** Whether the node belongs to an ascendancy. */
  readonly ascendancy: boolean;
  /** Name of the ascendancy of the node. Null for nodes of the main tree. */
  readonly ascendancy_name: string | null;
  readonly stats: readonly string[];
  readonly mastery_effects: readonly MasteryEffectView[];
  /** Oil (`PoE` 1) or Distilled Emotion (`PoE` 2) recipe names for anointing or instilling. */
  readonly recipe?: readonly string[] | undefined;
  /** Node icon path from upstream `tree.lua`. */
  readonly icon?: string | undefined;
  /** Inactive mastery icon path when present (`PoE` 1). */
  readonly inactive_icon?: string | undefined;
  /** Active mastery icon path when present (`PoE` 1). */
  readonly active_icon?: string | undefined;
  /** Background effect art drawn behind an allocated mastery or cluster. */
  readonly active_effect_image?: string | undefined;
  /** Whether a `PoE` 1 jewel socket is an outer-rim or child expansion socket. */
  readonly is_expansion_socket?: boolean | undefined;
  /** Optional reminder lines shown in muted italic text on the passive tooltip. */
  readonly reminder_text?: readonly string[] | undefined;
  /** Optional flavour lines shown in golden italic text on the passive tooltip. */
  readonly flavour_text?: readonly string[] | undefined;
  /** A choice that the node offers besides a mastery effect or a jewel. */
  readonly choice?: NodeChoice | undefined;
  /** Set by the UI when a choice of the user replaces the text and art of the node. */
  readonly replaced?: boolean | undefined;
  /** Whether a `PoE` 2 node has an Oracle unlock constraint (selects Oracle header art). */
  readonly unlock_constraint?: boolean | undefined;
}

/** Decorative background art drawn behind a passive tree group (`PoE` 1). */
interface TreeGroupBackgroundView {
  readonly x: number;
  readonly y: number;
  readonly image: string;
  readonly is_half_image: boolean;
}

/** Positioned background art for a base class or ascendancy (`PoE` 2). */
interface TreeClassBackgroundView {
  readonly class_name: string;
  readonly ascendancy_name?: string | undefined;
  readonly x: number;
  readonly y: number;
  readonly width: number;
  readonly height: number;
  readonly image: string;
}

/**
 * An edge that draws as an arc of the orbit circle around the group centre, as in upstream, and
 * not as a straight line. `from` is the lower node id of the edge.
 */
interface TreeArcView {
  readonly from: number;
  readonly to: number;
  readonly x: number;
  readonly y: number;
  readonly radius: number;
}

/** Passive tree allocation mode: `0` = main tree, `1` = weapon set 1, `2` = weapon set 2. */
// oxlint-disable-next-line eslint/no-magic-numbers
type AllocMode = 0 | 1 | 2;

/** Positioned cluster jewel subgraph nodes and straight edges for the active `PoE` 1 build. */
interface ClusterGraphView {
  readonly nodes: readonly TreeNodeView[];
  readonly edges: readonly (readonly [number, number])[];
}

/** Passive tree graph. Edges are `[from_id, to_id]` pairs. */
interface TreeGraphView {
  readonly version: string;
  readonly nodes: readonly TreeNodeView[];
  readonly edges: readonly (readonly [number, number])[];
  /** The edges that draw as orbit arcs. Absent when no edge does. */
  readonly arcs?: readonly TreeArcView[];
  /** Decorative group backgrounds (`PoE` 1). Absent when empty. */
  readonly group_backgrounds?: readonly TreeGroupBackgroundView[];
  /** Positioned class and ascendancy backgrounds (`PoE` 2). Absent when empty. */
  readonly class_backgrounds?: readonly TreeClassBackgroundView[];
  /** Ascendancies and bloodlines that the user can select. */
  readonly ascendancies?: readonly AscendancyView[];
  /** The lists of tattoos that nodes accept (`PoE` 1). Absent when empty. */
  readonly tattoo_groups?: readonly (readonly TattooView[])[];
}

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

/** Node power of every node with a finite power. */
interface NodePowerResult {
  readonly request: NodePowerRequest;
  /** Whether a decrease of the stat is an improvement. */
  readonly lower_is_better: boolean;
  readonly entries: readonly NodePowerEntry[];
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
  readonly query?: string | null | undefined;
}

/** Allocated passive and ascendancy point counts of the active spec. */
interface AllocationCounts {
  readonly points: number;
  readonly ascendancy: number;
  readonly total: number;
  /** Points used against `max_points`. `PoE` 2 does not count the smaller weapon set. */
  readonly budget_points: number;
  /** Passive point budget. `0` without a calculated build. */
  readonly max_points: number;
  /** Ascendancy point budget. `0` without a calculated build. */
  readonly max_ascendancy: number;
  /** Weapon set points and their budget. `PoE` 2 only. */
  readonly weapon_sets?: WeaponSetCounts | undefined;
}

/** Points of the two `PoE` 2 weapon sets and the budget of each set. */
interface WeaponSetCounts {
  readonly set1: number;
  readonly set2: number;
  readonly max: number;
}

/** The attribute that a `PoE` 2 attribute node gives. */
type PassiveAttribute = "dexterity" | "intelligence" | "strength";

/** The text and art that a node shows instead of its own after a choice of the user. */
interface NodeOverrideView {
  readonly node_id: number;
  readonly name: string;
  readonly icon: string | null;
  readonly active_effect_image: string | null;
  readonly stats: readonly string[];
}

/** The choice commands of the passive tree. Each one returns the updated build view. */
interface TreeChoiceCommands {
  /** Sets the attribute that newly allocated `PoE` 2 attribute nodes give. */
  setPathAttribute: (attribute: PassiveAttribute) => Promise<BuildView>;
  /** Puts a tattoo or runegraft on a `PoE` 1 node, or removes it with `null`. */
  setNodeTattoo: (nodeId: number, name: string | null) => Promise<BuildView>;
  /** The stat change of `setNodeTattoo`. */
  previewNodeTattoo: (nodeId: number, name: string) => Promise<NodeDiffPreview>;
  /** Removes every tattoo and runegraft of the active tree spec. */
  removeAllTattoos: () => Promise<BuildView>;
  /** Sets the attribute of an allocated `PoE` 2 attribute node. */
  setNodeAttribute: (nodeId: number, attribute: PassiveAttribute) => Promise<BuildView>;
}

export type {
  AllocMode,
  AllocationCounts,
  AnointRankEntry,
  AnointRankResult,
  AscendancyView,
  ClusterGraphView,
  MasteryEffectView,
  NodeOverrideView,
  NodePowerEntry,
  NodePowerRequest,
  NodePowerResult,
  PassiveAttribute,
  PowerMetric,
  PowerStat,
  RankAnointsInput,
  TattooView,
  TreeArcView,
  TreeChoiceCommands,
  TreeClassBackgroundView,
  TreeGraphView,
  TreeGroupBackgroundView,
  TreeNodeKind,
  TreeNodeView,
  WeaponSetCounts,
};
export type { PassiveTreeAnnotations } from "../tree-annotations";
