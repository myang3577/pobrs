// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeGraphView, TreeNodeView } from "../../backend/types";
import { useCallback, useEffect, useMemo, useRef, useState } from "react";

const DEFAULT_BUILD_GENERATION = 0;

interface MasterySelectionOptions {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly hasBuild: boolean;
  readonly buildGeneration?: number | undefined;
  readonly pathTo: (nodeId: number) => readonly number[] | undefined;
  readonly onPathNodeClick: (nodeId: number) => unknown;
  readonly onToggleNode: (nodeId: number) => unknown;
}

interface SelectionState {
  readonly id: number;
  readonly generation: number;
}

function findSelectedMastery(
  selection: SelectionState | undefined,
  buildGeneration: number,
  nodes: {
    readonly allocatedSet: ReadonlySet<number>;
    readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  },
): TreeNodeView | undefined {
  if (
    selection === undefined ||
    selection.generation !== buildGeneration ||
    !nodes.allocatedSet.has(selection.id)
  ) {
    return undefined;
  }
  return nodes.nodeById.get(selection.id);
}

function useTreeNodeMaps(
  tree: TreeGraphView,
  allocated: readonly number[],
): {
  readonly allocatedSet: ReadonlySet<number>;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
} {
  const nodeById = useMemo(() => new Map(tree.nodes.map((node) => [node.id, node])), [tree.nodes]);
  const allocatedSet = useMemo(() => new Set(allocated), [allocated]);
  return { allocatedSet, nodeById };
}

async function allocationSucceeded(outcome: unknown): Promise<boolean> {
  if (outcome instanceof Promise) {
    const resolved: unknown = await outcome;
    return resolved !== false;
  }
  return true;
}

/** Tracks the currently selected allocated mastery node and handles mastery node clicks. */
function useMasterySelection(options: MasterySelectionOptions): {
  selectedMastery: TreeNodeView | undefined;
  handleCanvasNodeClick: (nodeId: number) => void;
  handleUnallocateMastery: (nodeId: number) => void;
  handleCloseMastery: () => void;
} {
  const {
    allocated,
    buildGeneration = DEFAULT_BUILD_GENERATION,
    hasBuild,
    onPathNodeClick,
    onToggleNode,
    pathTo,
    tree,
  } = options;
  const [selection, setSelection] = useState<SelectionState>();
  const generationRef = useRef(buildGeneration);
  const { allocatedSet, nodeById } = useTreeNodeMaps(tree, allocated);

  useEffect(() => {
    generationRef.current = buildGeneration;
  }, [buildGeneration]);

  if (
    selection !== undefined &&
    (selection.generation !== buildGeneration || !hasBuild || !allocatedSet.has(selection.id))
  ) {
    setSelection(undefined);
  }

  const selectAfterAllocation = useCallback(
    async (nodeId: number, activeGeneration: number) => {
      if (
        (await allocationSucceeded(onPathNodeClick(nodeId))) &&
        generationRef.current === activeGeneration
      ) {
        setSelection({ generation: activeGeneration, id: nodeId });
      }
    },
    [onPathNodeClick],
  );

  const handleCanvasNodeClick = useCallback(
    (nodeId: number) => {
      if (nodeById.get(nodeId)?.kind !== "mastery") {
        onPathNodeClick(nodeId);
        return;
      }
      if (allocatedSet.has(nodeId)) {
        setSelection({ generation: buildGeneration, id: nodeId });
        return;
      }
      if (!hasBuild || pathTo(nodeId) === undefined) {
        return;
      }
      void selectAfterAllocation(nodeId, buildGeneration);
    },
    [
      allocatedSet,
      buildGeneration,
      hasBuild,
      nodeById,
      onPathNodeClick,
      pathTo,
      selectAfterAllocation,
    ],
  );

  return {
    handleCanvasNodeClick,
    handleCloseMastery: () => {
      setSelection(undefined);
    },
    handleUnallocateMastery: (nodeId) => {
      setSelection(undefined);
      onToggleNode(nodeId);
    },
    selectedMastery: findSelectedMastery(selection, buildGeneration, { allocatedSet, nodeById }),
  };
}

export { useMasterySelection };
