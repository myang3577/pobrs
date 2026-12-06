// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  ClusterGraphView,
  JewelItemView,
  TreeGraphView,
  TreeJewelSocketView,
} from "../backend/types";
import { clusterSocketIds, mergeClusterGraph } from "./path/merge-cluster-graph";
import type { JSX } from "react";
import { JewelSockets } from "./JewelSockets";
import type { PassiveTreeAnnotations } from "../backend/tree-annotations";
import { SetSelector } from "../tabs/sets/SetSelector";
import type { SetSelectorProps } from "../tabs/sets/SetSelector";
import { TreeCanvas } from "./TreeCanvas";
import type { TreeCanvasProps } from "./TreeCanvas";
import { indexAnnotations } from "./draw/annotations";
import { socketRadii } from "./draw/jewel-radius";
import { useMemo } from "react";

const NO_SOCKETS: readonly TreeJewelSocketView[] = [];
const NO_JEWELS: readonly JewelItemView[] = [];

interface TreeTabProps extends Omit<
  TreeCanvasProps,
  "annotations" | "clusterSockets" | "tree" | "jewelRadii"
> {
  readonly tree: TreeGraphView | undefined;
  /**
   * Item and jewel annotations of the active tree. Absent when the engine did not evaluate the
   * build: the jewel rings then come from the jewel text.
   */
  readonly treeAnnotations?: PassiveTreeAnnotations | undefined;
  /** Positioned cluster jewel nodes and edges for the active `PoE` 1 build. */
  readonly clusterGraph?: ClusterGraphView | undefined;
  /** Allocated jewel sockets of the active spec. */
  readonly jewelSockets?: readonly TreeJewelSocketView[] | undefined;
  readonly jewelItems?: readonly JewelItemView[] | undefined;
  readonly onSetTreeJewel?: ((nodeId: number, itemId: number | null) => void) | undefined;
  /** Tree spec selector above the tree. Hidden when omitted. */
  readonly specs?: Pick<SetSelectorProps, "active" | "sets"> & {
    readonly handleSelect: SetSelectorProps["onSelect"];
    readonly handleCreate: SetSelectorProps["onCreate"];
    readonly handleDuplicate: SetSelectorProps["onDuplicate"];
    readonly handleRename: SetSelectorProps["onRename"];
    readonly handleDelete: SetSelectorProps["onDelete"];
  };
}

/** Interactive passive tree. A click allocates the path to a node, or unallocates a node. */
function TreeTab({
  tree,
  clusterGraph,
  game,
  specs,
  jewelSockets = NO_SOCKETS,
  jewelItems = NO_JEWELS,
  treeAnnotations,
  onSetTreeJewel,
  allocated,
  allocationCounts,
  masteryEffects,
  weaponSet1Nodes,
  weaponSet2Nodes,
  hasBuild,
  buildGeneration,
  buildRevision,
  onToggleNode,
  onAllocatePath,
  onSetMasteryEffect,
  onPreviewNode,
  onPreviewPath,
  computeNodePower,
}: TreeTabProps): JSX.Element {
  const clusterSockets = useMemo(() => clusterSocketIds(clusterGraph), [clusterGraph]);
  const jewelRadii = useMemo(
    () =>
      socketRadii(
        game,
        { clusterSockets, items: jewelItems, sockets: jewelSockets },
        treeAnnotations?.jewel_radii,
      ),
    [game, clusterSockets, jewelSockets, jewelItems, treeAnnotations],
  );
  const annotations = useMemo(() => indexAnnotations(treeAnnotations), [treeAnnotations]);
  const mergedTree = useMemo((): TreeGraphView | undefined => {
    if (tree === undefined) {
      return undefined;
    }
    return mergeClusterGraph(tree, clusterGraph);
  }, [tree, clusterGraph]);
  return (
    <section aria-label="Tree" className="tab-panel">
      {specs !== undefined && (
        <SetSelector
          kind="tree_spec"
          label="Tree Spec"
          sets={specs.sets}
          active={specs.active}
          onSelect={specs.handleSelect}
          onCreate={specs.handleCreate}
          onDuplicate={specs.handleDuplicate}
          onRename={specs.handleRename}
          onDelete={specs.handleDelete}
        />
      )}
      {hasBuild && onSetTreeJewel !== undefined && (
        <JewelSockets sockets={jewelSockets} items={jewelItems} onSetJewel={onSetTreeJewel} />
      )}
      {tree === undefined && (
        <p className="muted">
          Load game data for the active game (Import tab) to view its passive tree.
        </p>
      )}
      {tree !== undefined && mergedTree !== undefined && (
        <TreeCanvas
          key={`${tree.version}:${tree.nodes.length}`}
          tree={mergedTree}
          allocated={allocated}
          allocationCounts={allocationCounts}
          masteryEffects={masteryEffects}
          game={game}
          jewelRadii={jewelRadii}
          clusterSockets={clusterSockets}
          annotations={annotations}
          weaponSet1Nodes={weaponSet1Nodes}
          weaponSet2Nodes={weaponSet2Nodes}
          hasBuild={hasBuild}
          buildGeneration={buildGeneration}
          buildRevision={buildRevision}
          onToggleNode={onToggleNode}
          onAllocatePath={onAllocatePath}
          onSetMasteryEffect={onSetMasteryEffect}
          onPreviewNode={onPreviewNode}
          onPreviewPath={onPreviewPath}
          computeNodePower={computeNodePower}
        />
      )}
    </section>
  );
}

export { TreeTab };
