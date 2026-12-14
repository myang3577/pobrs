// The node path holds read-only sets and maps, but the rule does not accept them.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AllocMode, TreeNodeView } from "../../backend/types";
import type { NodePath } from "./use-tree-path";
import type { NodeWarnings } from "../overlay/tooltip/tooltip-props";
import { missingUnlockNodes } from "./global-nodes";
import { useMemo } from "react";

/** The `PoE` 2 weapon set and unlock lines of the tooltip of `node`. */
function useNodeWarnings(
  node: TreeNodeView | undefined,
  nodePath: Pick<NodePath, "allocatedSet" | "globalBlock" | "nodeById">,
  allocMode: AllocMode,
): NodeWarnings | undefined {
  const { allocatedSet, globalBlock, nodeById } = nodePath;
  return useMemo((): NodeWarnings | undefined => {
    if (node === undefined) {
      return undefined;
    }
    return {
      globalBlock: globalBlock(node.id, allocMode),
      requiredNodes: missingUnlockNodes(node, allocatedSet, nodeById),
    };
  }, [allocMode, allocatedSet, globalBlock, node, nodeById]);
}

export { useNodeWarnings };
