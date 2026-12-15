// The node path holds read-only sets and maps, but the rule does not accept them.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, TreeNodeView } from "../../backend/types";
import type { NodePath } from "./use-tree-path";
import type { NodeWarnings } from "../overlay/tooltip/tooltip-props";
import { shownHover } from "./locked-nodes";
import { useMemo } from "react";

interface NodeTooltip<Hover> {
  /**
   * The hovered node when it shows. Upstream shows no tooltip for an allocated node whose unlock
   * constraint is unmet.
   */
  readonly tooltipHover: Hover | undefined;
  /** The `PoE` 2 weapon set lines of the tooltip. */
  readonly warnings: NodeWarnings | undefined;
}

/** The hover that shows a tooltip, and the `PoE` 2 weapon set lines of the tooltip. */
function useNodeTooltip<Hover extends { readonly node: TreeNodeView }>(
  hover: Hover | undefined,
  locked: ReadonlySet<number>,
  path: { readonly allocMode: AllocMode; readonly nodePath: Pick<NodePath, "globalBlock"> },
): NodeTooltip<Hover> {
  const { allocMode, nodePath } = path;
  const { globalBlock } = nodePath;
  const tooltipHover = shownHover(hover, locked);
  const node = tooltipHover?.node;
  const warnings = useMemo((): NodeWarnings | undefined => {
    if (node === undefined) {
      return undefined;
    }
    return { globalBlock: globalBlock(node.id, allocMode) };
  }, [allocMode, globalBlock, node]);
  return { tooltipHover, warnings };
}

export { useNodeTooltip };
