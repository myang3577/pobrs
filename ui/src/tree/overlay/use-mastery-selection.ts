// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeGraphView, TreeNodeView } from "../../backend/types";
import { useCallback, useMemo, useState } from "react";

interface MasterySelectionOptions {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly pathTo: (nodeId: number) => readonly number[] | undefined;
  readonly onPathNodeClick: (nodeId: number) => void;
  readonly onToggleNode: (nodeId: number) => void;
}

function findSelectedMastery(
  selectedId: number | undefined,
  allocatedSet: ReadonlySet<number>,
  nodeById: ReadonlyMap<number, TreeNodeView>,
): TreeNodeView | undefined {
  if (selectedId === undefined || !allocatedSet.has(selectedId)) {
    return undefined;
  }
  return nodeById.get(selectedId);
}

/** Tracks the currently selected allocated mastery node and handles mastery node clicks. */
function useMasterySelection(options: MasterySelectionOptions): {
  selectedMastery: TreeNodeView | undefined;
  handleCanvasNodeClick: (nodeId: number) => void;
  handleUnallocateMastery: (nodeId: number) => void;
  handleCloseMastery: () => void;
} {
  const { tree, allocated, pathTo, onPathNodeClick, onToggleNode } = options;
  const [selectedId, setSelectedId] = useState<number>();
  const nodeById = useMemo(() => new Map(tree.nodes.map((node) => [node.id, node])), [tree.nodes]);
  const allocatedSet = useMemo(() => new Set(allocated), [allocated]);
  const handleCanvasNodeClick = useCallback(
    (nodeId: number) => {
      if (nodeById.get(nodeId)?.kind !== "mastery") {
        onPathNodeClick(nodeId);
        return;
      }
      if (allocatedSet.has(nodeId)) {
        setSelectedId(nodeId);
        return;
      }
      if (pathTo(nodeId) !== undefined) {
        onPathNodeClick(nodeId);
        setSelectedId(nodeId);
      }
    },
    [allocatedSet, nodeById, onPathNodeClick, pathTo],
  );
  const selectedMastery = findSelectedMastery(selectedId, allocatedSet, nodeById);
  return {
    handleCanvasNodeClick,
    handleCloseMastery: () => {
      setSelectedId(undefined);
    },
    handleUnallocateMastery: (nodeId) => {
      setSelectedId(undefined);
      onToggleNode(nodeId);
    },
    selectedMastery,
  };
}

export { useMasterySelection };
