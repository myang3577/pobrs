import type { AllocMode, NodeDiffPreview, TreeNodeView } from "../../backend/types";
import { useMemo } from "react";
import { useNodeDiff } from "../overlay/use-node-diff";

/** A path of this length or more adds more than the hovered node. */
const MIN_MULTI_NODE_PATH = 2;

/** The path to an allocated node is empty. */
const ALLOCATED_PATH = 0;

type PreviewAlone = (nodeId: number, weaponSet: AllocMode) => Promise<NodeDiffPreview>;

interface AlonePreviewOptions {
  readonly hoverId: number | undefined;
  readonly hoverKind: TreeNodeView["kind"] | undefined;
  /** The path to the hovered node. Empty for an allocated node, `undefined` when unreachable. */
  readonly targetPath: readonly number[] | undefined;
  readonly allocMode: AllocMode;
  readonly hasBuild: boolean;
  readonly revision: string;
  readonly previewNodeAlone: PreviewAlone | undefined;
}

/**
 * Whether the hovered node needs its own preview: an allocated node, whose removal can also
 * remove the nodes that depend on it, or an unallocated node at the end of a longer path.
 */
function needsAlonePreview(options: AlonePreviewOptions): boolean {
  const { hoverKind, targetPath } = options;
  if (targetPath === undefined) {
    return false;
  }
  if (targetPath.length === ALLOCATED_PATH) {
    // A click on an allocated mastery opens its effects, so it has no preview.
    return hoverKind !== "mastery";
  }
  return targetPath.length >= MIN_MULTI_NODE_PATH;
}

/**
 * The stat change of this node alone, like upstream `PassiveTreeView:AddNodeTooltip`: of
 * allocating only the node without its path, or of removing only the node without the nodes that
 * depend on it.
 */
function useAlonePreview(options: AlonePreviewOptions): NodeDiffPreview | undefined {
  const { allocMode, hoverId, previewNodeAlone } = options;
  const needed = needsAlonePreview(options);
  const load = useMemo((): (() => Promise<NodeDiffPreview>) | undefined => {
    if (!needed || hoverId === undefined || previewNodeAlone === undefined) {
      return undefined;
    }
    return async () => previewNodeAlone(hoverId, allocMode);
  }, [allocMode, hoverId, needed, previewNodeAlone]);
  return useNodeDiff({
    canPreview: options.hasBuild,
    hoveredNodeId: hoverId,
    load,
    revision: options.revision,
  });
}

export { useAlonePreview };
export type { PreviewAlone };
