// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeGraphView, TreeNodeView } from "../../backend/types";
import { useCallback, useMemo, useState } from "react";

const DEFAULT_BUILD_GENERATION = 0;

interface MasterySelectionOptions {
  readonly tree: TreeGraphView;
  readonly allocated: readonly number[];
  readonly hasBuild: boolean;
  readonly buildGeneration?: number | undefined;
  readonly pathTo: (nodeId: number) => readonly number[] | undefined;
  /** Allocates the path to a node, or unallocates an allocated node. */
  readonly onPathNodeClick: (nodeId: number) => unknown;
  /** Sets the effect of an allocated mastery. */
  readonly onSetEffect: ((nodeId: number, effectId: number) => void) | undefined;
}

interface SelectionState {
  readonly id: number;
  readonly generation: number;
  /** Whether the mastery was allocated when the popup opened. */
  readonly allocated: boolean;
}

/** The mastery of the open popup, and whether it was allocated when the popup opened. */
interface SelectedMastery {
  readonly node: TreeNodeView;
  readonly allocated: boolean;
}

function findSelectedMastery(
  selection: SelectionState | undefined,
  nodeById: ReadonlyMap<number, TreeNodeView>,
): SelectedMastery | undefined {
  const node = nodeById.get(selection?.id ?? Number.NaN);
  if (selection === undefined || node === undefined) {
    return undefined;
  }
  return { allocated: selection.allocated, node };
}

/** Whether a new build, or an edit that allocates or unallocates the mastery, ends the popup. */
function isStale(
  selection: SelectionState,
  current: {
    readonly allocated: ReadonlySet<number>;
    readonly buildGeneration: number;
    readonly hasBuild: boolean;
  },
): boolean {
  return (
    selection.generation !== current.buildGeneration ||
    !current.hasBuild ||
    current.allocated.has(selection.id) !== selection.allocated
  );
}

async function allocationSucceeded(outcome: unknown): Promise<boolean> {
  if (outcome instanceof Promise) {
    const resolved: unknown = await outcome;
    return resolved !== false;
  }
  return true;
}

type EffectChoice = (nodeId: number, effectId: number) => void;

/**
 * The choice of an effect: it closes the popup, allocates an unallocated mastery, and then sets
 * the effect (`TreeTab:SaveMasteryPopup`). `undefined` when the build cannot set effects.
 */
function effectSelector(context: {
  readonly allocated: ReadonlySet<number>;
  readonly onClose: () => void;
  readonly onPathNodeClick: (nodeId: number) => unknown;
  readonly onSetEffect: EffectChoice | undefined;
}): EffectChoice | undefined {
  const { allocated, onClose, onPathNodeClick, onSetEffect } = context;
  if (onSetEffect === undefined) {
    return undefined;
  }
  async function allocateWithEffect(nodeId: number, effectId: number): Promise<void> {
    if (await allocationSucceeded(onPathNodeClick(nodeId))) {
      onSetEffect?.(nodeId, effectId);
    }
  }
  return (nodeId, effectId) => {
    onClose();
    if (allocated.has(nodeId)) {
      onSetEffect(nodeId, effectId);
    } else {
      void allocateWithEffect(nodeId, effectId);
    }
  };
}

/**
 * The mastery popup of upstream `TreeTab:OpenMasteryPopup`. A left click on an unallocated
 * mastery that has a path opens it, and the chosen effect allocates the mastery. A left click on
 * an allocated mastery unallocates it, and a right click opens the popup.
 */
function useMasterySelection(options: MasterySelectionOptions): {
  selectedMastery: SelectedMastery | undefined;
  handleCanvasNodeClick: (nodeId: number) => void;
  handleOpenMastery: (nodeId: number) => void;
  /** Chooses an effect. Absent when the build cannot change effects. */
  handleSelectEffect: ((nodeId: number, effectId: number) => void) | undefined;
  handleCloseMastery: () => void;
} {
  const {
    allocated,
    buildGeneration = DEFAULT_BUILD_GENERATION,
    hasBuild,
    onPathNodeClick,
    onSetEffect,
    pathTo,
    tree,
  } = options;
  const [selection, setSelection] = useState<SelectionState>();
  const nodeById = useMemo(() => new Map(tree.nodes.map((node) => [node.id, node])), [tree.nodes]);
  const allocatedSet = useMemo(() => new Set(allocated), [allocated]);

  if (
    selection !== undefined &&
    isStale(selection, { allocated: allocatedSet, buildGeneration, hasBuild })
  ) {
    setSelection(undefined);
  }

  const handleCanvasNodeClick = useCallback(
    (nodeId: number) => {
      if (nodeById.get(nodeId)?.kind !== "mastery" || allocatedSet.has(nodeId)) {
        onPathNodeClick(nodeId);
        return;
      }
      if (hasBuild && pathTo(nodeId) !== undefined) {
        setSelection({ allocated: false, generation: buildGeneration, id: nodeId });
      }
    },
    [allocatedSet, buildGeneration, hasBuild, nodeById, onPathNodeClick, pathTo],
  );

  const handleOpenMastery = useCallback(
    (nodeId: number) => {
      setSelection({ allocated: true, generation: buildGeneration, id: nodeId });
    },
    [buildGeneration],
  );

  return {
    handleCanvasNodeClick,
    handleCloseMastery: () => {
      setSelection(undefined);
    },
    handleOpenMastery,
    handleSelectEffect: effectSelector({
      allocated: allocatedSet,
      onClose: () => {
        setSelection(undefined);
      },
      onPathNodeClick,
      onSetEffect,
    }),
    selectedMastery: findSelectedMastery(selection, nodeById),
  };
}

export { useMasterySelection };
export type { SelectedMastery };
