import type { JewelItemView, NodeDiffPreview, TreeNodeView } from "../../../backend/types";
import type { Point, Size } from "../../tree-geometry";
import type { ThresholdAttribute, TimelessNodeAnnotation } from "../../../backend/tree-annotations";
import type { ComparedJewels } from "./socket/compared-jewel";
import type { GlobalNodeBlock } from "../../path/global-nodes";

interface TooltipHover {
  readonly node: TreeNodeView;
  readonly point: Point;
}

/** The `PoE` 2 lines of a node that the spec cannot allocate or remove now. */
interface NodeWarnings {
  /** Why a click on the global node does nothing in the selected weapon set. */
  readonly globalBlock: GlobalNodeBlock | undefined;
  /** The names of the nodes that a path to the node needs and the spec lacks. */
  readonly requiredNodes: readonly string[];
}

interface TreeTooltipProps {
  readonly hover: TooltipHover;
  readonly containerSize: Size;
  /** Points of the path to the node. 0 for an allocated node. */
  readonly pathLength: number;
  /** The number of nodes of the Shift trace, when the node is part of it. */
  readonly tracedNodes?: number | undefined;
  readonly preview: NodeDiffPreview | undefined;
  /** Raw item text of the jewel socketed in the hovered allocated socket, if any. */
  readonly socketedJewel?: JewelItemView | undefined;
  /** Whether the hovered socket node is allocated on the active spec. */
  readonly isAllocatedSocket?: boolean | undefined;
  /** The jewels of a compared build of the Compare tab. */
  readonly comparedJewels?: ComparedJewels | undefined;
  /** Whether right-clicking an allocated socket can assign or remove a jewel. */
  readonly canEditJewel?: boolean | undefined;
  /** The effect that the active spec allocates on the hovered mastery. */
  readonly masteryEffect?: number | undefined;
  /** The effect that the compared spec allocates on the hovered mastery, when it differs. */
  readonly comparedMasteryEffect?: number | undefined;
  /** Mastery effect IDs already allocated on other mastery nodes of the active spec. */
  readonly takenMasteryEffectIds?: readonly number[] | undefined;
  /** The change of a timeless jewel in range. */
  readonly timeless?: TimelessNodeAnnotation | undefined;
  /** The distance of an allocated socket to the class start. */
  readonly startDistance?: number | undefined;
  /** The threshold jewel attributes that a socket supports in the build. */
  readonly thresholdAttributes?: readonly ThresholdAttribute[] | undefined;
  /** The stat change of the node alone, without its path or the nodes that depend on it. */
  readonly alone?: NodeDiffPreview | undefined;
  /** The gold to refund one passive point at the character level. */
  readonly goldPerPoint?: number | undefined;
  /** The `PoE` 2 weapon set and unlock lines of the node. */
  readonly warnings?: NodeWarnings | undefined;
  /** The `PoE` 2 build note of the node. Absent in `PoE` 1, which has no notes. */
  readonly note?: { readonly text: string | undefined } | undefined;
}

export type { NodeWarnings, TreeTooltipProps };
