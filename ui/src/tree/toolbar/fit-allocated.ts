// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { NODE_RADIUS, fitTransform } from "../tree-geometry";
import type { Size, ViewTransform } from "../tree-geometry";
import type { TreeNodeView } from "../../backend/types";

/** Room around the allocated nodes, in tree units, so that the largest node frame is not cut. */
const FIT_PADDING = NODE_RADIUS.keystone * 2;

/**
 * The transform that fits the allocated nodes in the canvas, or `undefined` when the tree has none
 * of them. The view then falls back to the fit of the whole tree.
 */
function fitAllocatedTransform(
  nodes: readonly TreeNodeView[],
  allocated: readonly number[],
  size: Size,
): ViewTransform | undefined {
  const ids = new Set(allocated);
  const picked = nodes.filter((node) => ids.has(node.id));
  if (picked.length === 0) {
    return undefined;
  }
  return fitTransform(picked, size, FIT_PADDING);
}

export { fitAllocatedTransform };
