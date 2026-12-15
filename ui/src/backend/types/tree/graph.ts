// Tauri payloads serialize Rust Option::None as JSON null.

import type { BuildView } from "../index";

type TreeNodeKind = "normal" | "notable" | "keystone" | "mastery" | "socket" | "start";

/** A variant of a `PoE` 2 multiple-choice variant node. */
interface NodeVariantView {
  /** Effect ID that the build saves. */
  readonly effect_id: number;
  readonly name: string;
  readonly stats: readonly string[];
}

/**
 * The variant of a multiple-choice node that a `PoE` 2 node needs to show. A preview node has no
 * effect: it shows while its variant node has no variant, and the user cannot allocate it.
 */
interface VariantRequirement {
  readonly node_id: number;
  readonly effect_id: number | null;
}

/**
 * A choice that a node offers: the attribute that a `PoE` 2 node gives, the variant of a `PoE` 2
 * multiple-choice node, the class of a `PoE` 1 class start, or a `PoE` 1 tattoo of one of the
 * groups of the tree.
 */
type NodeChoice =
  | { readonly kind: "attribute" }
  | { readonly kind: "variant"; readonly variants: readonly NodeVariantView[] }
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
  /** Indexes of the lines of `stats` that the parser does not support. */
  readonly unsupported_lines: readonly number[];
}

/** A skill that a passive node grants. */
interface NodeGrantedSkill {
  readonly skill_id: string;
  readonly level: number;
}

/** The frame art of a `PoE` 2 node in each state (upstream `nodeOverlay`). */
interface NodeOverlay {
  /** Frame of an allocated or hovered node. */
  readonly alloc: string;
  /** Frame of a node on the previewed path. */
  readonly path: string;
  /** Frame of any other node. */
  readonly unalloc: string;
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
  /** Indexes of the lines of `stats` that the parser does not support. Upstream shows them red. */
  readonly unsupported_lines: readonly number[];
  /** Skills that the node grants, for the skill tooltip next to the node tooltip. */
  readonly granted_skills: readonly NodeGrantedSkill[];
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
  /** Frame art of a `PoE` 2 node whose frame differs from the frame of its node type. */
  readonly node_overlay?: NodeOverlay | undefined;
  /** Connector art of a `PoE` 2 node, which its connectors use before the default art. */
  readonly connection_art?: string | undefined;
  /** Whether a `PoE` 1 jewel socket is an outer-rim or child expansion socket. */
  readonly is_expansion_socket?: boolean | undefined;
  /** Whether a `PoE` 2 notable holds a jewel (`containJewelSocket`). It draws as a socket. */
  readonly contain_jewel_socket?: boolean | undefined;
  /** Optional reminder lines shown in muted italic text on the passive tooltip. */
  readonly reminder_text?: readonly string[] | undefined;
  /** Optional flavour lines shown in golden italic text on the passive tooltip. */
  readonly flavour_text?: readonly string[] | undefined;
  /** A choice that the node offers besides a mastery effect or a jewel. */
  readonly choice?: NodeChoice | undefined;
  /** Set by the UI when a choice of the user replaces the text and art of the node. */
  readonly replaced?: boolean | undefined;
  /** Ascendancy of a `PoE` 2 Oracle unlock constraint. It selects the Oracle header art. */
  readonly unlock_ascendancy?: string | undefined;
  /** Nodes that a path to this `PoE` 2 node needs allocated first. Absent when empty. */
  readonly unlock_nodes?: readonly number[] | undefined;
  /** The variant that the node needs to show (`PoE` 2). */
  readonly variant_requirement?: VariantRequirement | undefined;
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

/** Passive tree allocation mode: `0` = main tree, `1..=3` = weapon sets 1..=3. */
// oxlint-disable-next-line eslint/no-magic-numbers
type AllocMode = 0 | 1 | 2 | 3;

/** Positioned cluster jewel subgraph nodes and straight edges for the active `PoE` 1 build. */
interface ClusterGraphView {
  readonly nodes: readonly TreeNodeView[];
  readonly edges: readonly (readonly [number, number])[];
}

/** The art of an image-only node (`PoE` 2), which draws faintly behind its group. */
interface TreeImageNodeView {
  readonly x: number;
  readonly y: number;
  /** Upstream sprite key of the art. */
  readonly image: string;
  /** Nodes that must all be allocated before the art shows. Absent when it always shows. */
  readonly unlock_nodes?: readonly number[];
}

/** A jewel radius of upstream `data.jewelRadii`, in tree units. */
interface JewelRadiusView {
  /** `Small` to `Massive`, `Variable` for a ring, or `Increased Small` and up (`PoE` 2). */
  readonly label: string;
  /** 0 for a full disc. */
  readonly inner: number;
  readonly outer: number;
  /** The `#rrggbb` color of the radius preview ring. */
  readonly color: `#${string}`;
  /** An upgraded Time-Lost jewel radius (`PoE` 2). The preview shows it only for such a jewel. */
  readonly increased: boolean;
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
  /** The art of the image-only nodes (`PoE` 2). Absent when empty. */
  readonly image_nodes?: readonly TreeImageNodeView[];
  /** Ascendancies and bloodlines that the user can select. */
  readonly ascendancies?: readonly AscendancyView[];
  /** The lists of tattoos that nodes accept (`PoE` 1). Absent when empty. */
  readonly tattoo_groups?: readonly (readonly TattooView[])[];
  /** All jewel radii, in upstream `data.jewelRadii` order. Absent when empty. */
  readonly jewel_radii?: readonly JewelRadiusView[];
  /** The options of the attribute nodes, in upstream order (`PoE` 2). Absent when empty. */
  readonly attribute_options?: readonly AttributeOptionView[];
}

/** The attribute option that a `PoE` 2 attribute node gives. */
type PassiveAttribute =
  | "cost_efficiency"
  | "damage"
  | "defences"
  | "dexterity"
  | "intelligence"
  | "strength";

/** An option of the `PoE` 2 attribute nodes. */
interface AttributeOptionView {
  readonly attribute: PassiveAttribute;
  /** Nodes of which one must be allocated to choose the option. Empty when every build can. */
  readonly unlocked_by: readonly number[];
}

/** The text and art that a node shows instead of its own after a choice of the user. */
interface NodeOverrideView {
  readonly node_id: number;
  readonly name: string;
  readonly icon: string | null;
  readonly active_effect_image: string | null;
  readonly stats: readonly string[];
  /** Effect ID of the chosen variant of a multiple-choice variant node (`PoE` 2). */
  readonly variant_effect_id?: number | undefined;
}

/** A variant to choose on a `PoE` 2 multiple-choice variant node. */
interface NodeVariantInput {
  readonly nodeId: number;
  readonly effectId: number;
  /** The nodes that allocate an unallocated variant node. */
  readonly path: readonly number[];
  /** The allocation mode of the path. */
  readonly mode: AllocMode;
}

/** The choice commands of the passive tree. Each one returns the updated build view. */
interface TreeChoiceCommands {
  /** Sets the attribute that newly allocated `PoE` 2 attribute nodes give. */
  setPathAttribute: (attribute: PassiveAttribute) => Promise<BuildView>;
  /** Puts a tattoo or runegraft on a `PoE` 1 node, or removes it with `null`. */
  setNodeTattoo: (nodeId: number, name: string | null) => Promise<BuildView>;
  /** Removes every tattoo and runegraft of the active tree spec. */
  removeAllTattoos: () => Promise<BuildView>;
  /** Sets the attribute of an allocated `PoE` 2 attribute node. */
  setNodeAttribute: (nodeId: number, attribute: PassiveAttribute) => Promise<BuildView>;
  /** Sets the author note of a `PoE` 2 node. Blank text removes the note. */
  setNodeNote: (nodeId: number, text: string) => Promise<BuildView>;
  /** Chooses the variant of a `PoE` 2 multiple-choice variant node, and allocates the node. */
  setNodeVariant: (input: NodeVariantInput) => Promise<BuildView>;
}

export type {
  NodeGrantedSkill,
  AllocMode,
  AttributeOptionView,
  AscendancyView,
  ClusterGraphView,
  JewelRadiusView,
  MasteryEffectView,
  NodeOverrideView,
  NodeVariantInput,
  NodeVariantView,
  PassiveAttribute,
  TattooView,
  TreeArcView,
  TreeChoiceCommands,
  TreeClassBackgroundView,
  TreeGraphView,
  TreeGroupBackgroundView,
  TreeImageNodeView,
  TreeNodeKind,
  TreeNodeView,
  VariantRequirement,
};
