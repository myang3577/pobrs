// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type {
  BuildView,
  ClusterGraphView,
  GameAssetManifest,
  IpcClient,
  JewelItemView,
  NodeOverrideView,
  TreeGraphView,
  TreeJewelSocketView,
  TreeSpecDiff,
} from "../backend/types";
import { TreeArtContext, useJewelRadii, useTreeArt } from "../assets/tree-sprites/tree-art";
import { clusterSocketIds, mergeClusterGraph } from "./path/merge-cluster-graph";
import type { JSX } from "react";
import type { TreeBarExtrasProps } from "./overlay/tools/tree-bar-extras";
import { TreeCanvas } from "./TreeCanvas";
import type { TreeCanvasProps } from "./use-tree-interaction";
import { applyNodeOverrides } from "./choices/node-overrides";
import { indexAnnotations } from "./draw/annotations";
import { treeBarExtras } from "./overlay/tools/tree-bar-extras";
import { useMemo } from "react";
import { useTreeSpecs } from "./toolbar/specs/use-tree-specs";

const NO_SOCKETS: readonly TreeJewelSocketView[] = [];
const NO_JEWELS: readonly JewelItemView[] = [];

interface TreeTabProps
  extends
    Omit<
      TreeCanvasProps,
      | "annotations"
      | "clusterSockets"
      | "jewelRadii"
      | "onManageSpecs"
      | "onSetTreeJewel"
      | "onStepSpec"
      | "specCompare"
      | "toolbarExtras"
      | "tree"
    >,
    Omit<TreeBarExtrasProps, "specCompare" | "specManager"> {
  readonly tree: TreeGraphView | undefined;
  /**
   * Item and jewel annotations of the active tree. Absent when the engine did not evaluate the
   * build: the jewel rings then come from the jewel text.
   */
  readonly treeAnnotations?: BuildView["tree_annotations"] | undefined;
  /** Positioned cluster jewel nodes and edges for the active `PoE` 1 build. */
  readonly clusterGraph?: ClusterGraphView | undefined;
  /** Nodes that show a choice of the user instead of their own text. */
  readonly nodeOverrides?: readonly NodeOverrideView[] | undefined;
  /** The visual assets of the game. Nodes draw as sprites with it, as plain shapes without. */
  readonly assetManifest?: GameAssetManifest | undefined;
  /** Increments on data reload so sheet URLs and caches refresh. */
  readonly assetRevision?: number | undefined;
  /** Active build base class name (used to select `PoE` 2 class wheel art). */
  readonly className?: string | null | undefined;
  /** Active build ascendancy name (used to select `PoE` 2 ascendancy center art). */
  readonly ascendancyName?: string | null | undefined;
  /** What a compared build of the Compare tab changes. It replaces the spec compare. */
  readonly compareDiff?: TreeSpecDiff | undefined;
  /** Lists the rows of the tree spec manager. */
  readonly listTreeSpecRows?: IpcClient["listTreeSpecRows"] | undefined;
}

interface TreeTabView {
  readonly annotations: ReturnType<typeof indexAnnotations>;
  readonly art: ReturnType<typeof useTreeArt>;
  readonly clusterSockets: ReturnType<typeof clusterSocketIds>;
  readonly jewelItems: readonly JewelItemView[];
  readonly jewelRadii: ReturnType<typeof useJewelRadii>;
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly mergedTree: TreeGraphView | undefined;
  readonly specs: ReturnType<typeof useTreeSpecs>;
}

function useTreeTabView(props: TreeTabProps): TreeTabView {
  const { clusterGraph, game, nodeOverrides, tree, treeAnnotations } = props;
  const jewelSockets = props.jewelSockets ?? NO_SOCKETS;
  const jewelItems = props.jewelItems ?? NO_JEWELS;
  const clusterSockets = useMemo(() => clusterSocketIds(clusterGraph), [clusterGraph]);
  const jewelRadii = useJewelRadii(
    game,
    { clusterSockets, items: jewelItems, sockets: jewelSockets },
    treeAnnotations?.jewel_radii,
  );
  const annotations = useMemo(() => indexAnnotations(treeAnnotations), [treeAnnotations]);
  const art = useTreeArt({
    ascendancyName: props.ascendancyName,
    assetRevision: props.assetRevision,
    className: props.className,
    items: jewelItems,
    manifest: props.assetManifest,
    sockets: jewelSockets,
  });
  const mergedTree = useMemo((): TreeGraphView | undefined => {
    if (tree === undefined) {
      return undefined;
    }
    return applyNodeOverrides(mergeClusterGraph(tree, clusterGraph), nodeOverrides);
  }, [tree, clusterGraph, nodeOverrides]);
  const specs = useTreeSpecs(props, mergedTree);
  return {
    annotations,
    art,
    clusterSockets,
    jewelItems,
    jewelRadii,
    jewelSockets,
    mergedTree,
    specs,
  };
}

/**
 * Interactive passive tree. It fills the tab above one bar of controls, like upstream
 * `TreeTab.lua`. A click allocates the path to a node, or unallocates a node.
 */
function TreeTab(props: TreeTabProps): JSX.Element {
  const { game, hasBuild, onSetTreeJewel, tree } = props;
  const view = useTreeTabView(props);
  const extras = treeBarExtras({
    ...props,
    specCompare: view.specs.compare,
    specManager: view.specs.manager,
  });
  if (tree === undefined || view.mergedTree === undefined) {
    return (
      <section aria-label="Tree" className="tab-panel tree-panel">
        <div className="tree-tab">
          <p className="muted tree-stage tree-empty">
            Load game data for the active game (Import/Export tab) to view its passive tree.
          </p>
          <div className="tree-toolbar">{extras}</div>
        </div>
      </section>
    );
  }
  return (
    <section aria-label="Tree" className="tab-panel tree-panel">
      <TreeArtContext value={view.art}>
        <TreeCanvas
          key={`${tree.version}:${tree.nodes.length}`}
          tree={view.mergedTree}
          allocated={props.allocated}
          allocationCounts={props.allocationCounts}
          masteryEffects={props.masteryEffects}
          game={game}
          jewelSockets={view.jewelSockets}
          jewelItems={view.jewelItems}
          comparedJewels={props.comparedJewels}
          jewelRadii={view.jewelRadii}
          clusterSockets={view.clusterSockets}
          annotations={view.annotations}
          weaponSet1Nodes={props.weaponSet1Nodes}
          weaponSet2Nodes={props.weaponSet2Nodes}
          hasBuild={hasBuild}
          buildGeneration={props.buildGeneration}
          buildRevision={props.buildRevision}
          onToggleNode={props.onToggleNode}
          onAllocatePath={props.onAllocatePath}
          onSetMasteryEffect={props.onSetMasteryEffect}
          previewMasteryEffect={props.previewMasteryEffect}
          onSetTreeJewel={onSetTreeJewel}
          onPreviewNode={props.onPreviewNode}
          onPreviewPath={props.onPreviewPath}
          previewNodeAlone={props.previewNodeAlone}
          computeNodePower={props.computeNodePower}
          specCompare={view.specs.compare.overlay}
          nodeChoices={props.nodeChoices}
          toolbarExtras={extras}
          onManageSpecs={view.specs.manager.handleOpen}
          onStepSpec={view.specs.manager.handleStep}
        />
      </TreeArtContext>
    </section>
  );
}

export { TreeTab };
export type { TreeTabProps };
