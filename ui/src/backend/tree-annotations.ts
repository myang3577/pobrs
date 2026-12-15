// Passive tree annotations of the build view. They mirror `pob_core::tree_annotations`.

/** A notable or keystone that an item allocates by name: a `PoE` 1 anoint or a `PoE` 2 instill. */
interface AnointedNode {
  readonly node_id: number;
  readonly name: string;
  /** Name of the item that allocates the node. */
  readonly source: string;
}

/** A passive node that a timeless jewel in range changes. */
interface TimelessNodeAnnotation {
  readonly node_id: number;
  /** Name of the node in the tree data. */
  readonly original_name: string;
  /** Name after the change. Equal to `original_name` when stats are only added. */
  readonly display_name: string;
  /** Stat lines that replace or add to the stats of the node. */
  readonly stats: readonly string[];
  /** True when `stats` replace the stats of the node, false when they add to them. */
  readonly replaced: boolean;
  readonly jewel_name: string;
}

/** The radius of a jewel in an allocated tree socket, in tree units. */
interface JewelRadiusHighlight {
  readonly socket_id: number;
  readonly item_name: string;
  readonly inner_radius: number;
  readonly outer_radius: number;
  /** An increased radius (`PoE` 2 upgraded Time-Lost jewel). The radius preview then shows the
   * increased radii. */
  readonly increased: boolean;
  /** Ids of the nodes inside the ring, in ascending order. */
  readonly affected_nodes: readonly number[];
}

/** The shortest allocated path from a `PoE` 1 jewel socket to the class start. */
interface ClassStartPath {
  readonly socket_id: number;
  /** Count of the allocated passives between the socket and the class start. */
  readonly distance: number;
  /** Whether the jewel in the socket scales with the distance (Split Personality). */
  readonly scales_jewel: boolean;
  /** Ids of the nodes of the path, with the socket and the class start. */
  readonly nodes: readonly number[];
}

/** An attribute of a threshold jewel that a jewel socket can support. */
type ThresholdAttribute = "dexterity" | "intelligence" | "strength";

/** A tree socket and the threshold jewel attributes that the nodes in its medium radius support. */
interface ThresholdSocket {
  readonly socket_id: number;
  /** Supported attributes, in upstream order. Never empty. */
  readonly attributes: readonly ThresholdAttribute[];
}

/** Item and jewel annotations of the active passive tree. Empty without game data. */
interface PassiveTreeAnnotations {
  readonly anointed_nodes: readonly AnointedNode[];
  readonly timeless_nodes: readonly TimelessNodeAnnotation[];
  readonly jewel_radii: readonly JewelRadiusHighlight[];
  /** `PoE` 1 only. */
  readonly class_start_paths: readonly ClassStartPath[];
  /** Tree sockets that can support threshold jewels, from the final node modifiers of the build. */
  readonly threshold_sockets: readonly ThresholdSocket[];
}

export type {
  AnointedNode,
  ClassStartPath,
  JewelRadiusHighlight,
  PassiveTreeAnnotations,
  ThresholdAttribute,
  ThresholdSocket,
  TimelessNodeAnnotation,
};
