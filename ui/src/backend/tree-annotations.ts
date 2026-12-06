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
  /** Ids of the nodes inside the ring, in ascending order. */
  readonly affected_nodes: readonly number[];
}

/** Item and jewel annotations of the active passive tree. Empty without game data. */
interface PassiveTreeAnnotations {
  readonly anointed_nodes: readonly AnointedNode[];
  readonly timeless_nodes: readonly TimelessNodeAnnotation[];
  readonly jewel_radii: readonly JewelRadiusHighlight[];
}

export type { AnointedNode, JewelRadiusHighlight, PassiveTreeAnnotations, TimelessNodeAnnotation };
