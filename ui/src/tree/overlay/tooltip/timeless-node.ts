import type { TimelessNodeAnnotation } from "../../../backend/tree-annotations";
import type { TreeNodeView } from "../../../backend/types";

/**
 * The node with the name and stats of a timeless jewel in range, like the conquered node of
 * upstream: replaced stats take the place of the stats of the node, added stats follow them.
 */
function timelessNode(
  node: TreeNodeView,
  timeless: TimelessNodeAnnotation | undefined,
): TreeNodeView {
  if (timeless === undefined) {
    return node;
  }
  if (timeless.replaced) {
    return { ...node, name: timeless.display_name, stats: timeless.stats, unsupported_lines: [] };
  }
  return { ...node, name: timeless.display_name, stats: [...node.stats, ...timeless.stats] };
}

export { timelessNode };
