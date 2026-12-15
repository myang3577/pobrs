// What a passive tree draws besides the allocation: the tree with the cluster jewel nodes and the
// Choices of the user, the jewels, their radii, the annotations, and the art.

import type {
  BuildView,
  ClusterGraphView,
  Game,
  GameAssetManifest,
  JewelItemView,
  NodeOverrideView,
  TreeGraphView,
  TreeJewelSocketView,
} from "../../../backend/types";
import { clusterSocketIds, mergeClusterGraph } from "../../path/merge-cluster-graph";
import { useJewelRadii, useTreeArt } from "../../../assets/tree-sprites/tree-art";
import { applyNodeOverrides } from "../../choices/node-overrides";
import { fixedJewelRadii } from "../radius/jewel-radius";
import { indexAnnotations } from "../annotations";
import { useMemo } from "react";
import { withVisibleVariants } from "../../choices/variants/variant-visibility";

const NO_SOCKETS: readonly TreeJewelSocketView[] = [];
const NO_JEWELS: readonly JewelItemView[] = [];

/** The build data of a tree drawing. */
interface TreeSceneInput {
  readonly game: Game;
  readonly tree: TreeGraphView | undefined;
  readonly jewelSockets?: readonly TreeJewelSocketView[] | undefined;
  readonly jewelItems?: readonly JewelItemView[] | undefined;
  /**
   * Item and jewel annotations of the active tree. Absent when the engine did not evaluate the
   * build: the jewel rings then come from the jewel text.
   */
  readonly treeAnnotations?: BuildView["tree_annotations"] | undefined;
  /** Positioned cluster jewel nodes and edges for the active `PoE` 1 build. */
  readonly clusterGraph?: ClusterGraphView | undefined;
  /** Nodes that show a choice of the user instead of their own text. */
  readonly nodeOverrides?: readonly NodeOverrideView[] | undefined;
  /** Allocated node IDs. The nodes of variants that the build did not choose do not show. */
  readonly allocated: readonly number[];
  /** The visual assets of the game. Nodes draw as sprites with it, as plain shapes without. */
  readonly assetManifest?: GameAssetManifest | undefined;
  /** Increments on data reload so sheet URLs and caches refresh. */
  readonly assetRevision?: number | undefined;
  /** Base class name (used to select `PoE` 2 class wheel art). */
  readonly className?: string | null | undefined;
  /** Ascendancy name (used to select `PoE` 2 ascendancy center art). */
  readonly ascendancyName?: string | null | undefined;
}

interface TreeScene {
  readonly annotations: ReturnType<typeof indexAnnotations>;
  readonly art: ReturnType<typeof useTreeArt>;
  readonly clusterSockets: ReturnType<typeof clusterSocketIds>;
  readonly jewelItems: readonly JewelItemView[];
  readonly jewelRadii: ReturnType<typeof useJewelRadii>;
  readonly jewelSockets: readonly TreeJewelSocketView[];
  readonly mergedTree: TreeGraphView | undefined;
}

function useTreeScene(input: TreeSceneInput): TreeScene {
  const { allocated, clusterGraph, game, nodeOverrides, tree, treeAnnotations } = input;
  const jewelSockets = input.jewelSockets ?? NO_SOCKETS;
  const jewelItems = input.jewelItems ?? NO_JEWELS;
  const clusterSockets = useMemo(() => clusterSocketIds(clusterGraph), [clusterGraph]);
  const fixedRadii = useMemo(() => fixedJewelRadii(tree?.jewel_radii), [tree]);
  const jewelRadii = useJewelRadii(
    game,
    {
      clusterSockets,
      fixedRadii,
      items: jewelItems,
      sockets: jewelSockets,
    },
    treeAnnotations?.jewel_radii,
  );
  const annotations = useMemo(() => indexAnnotations(treeAnnotations), [treeAnnotations]);
  const art = useTreeArt({
    ascendancyName: input.ascendancyName,
    assetRevision: input.assetRevision,
    className: input.className,
    items: jewelItems,
    manifest: input.assetManifest,
    sockets: jewelSockets,
  });
  const mergedTree = useMemo((): TreeGraphView | undefined => {
    if (tree === undefined) {
      return undefined;
    }
    const visible = withVisibleVariants(tree, allocated, nodeOverrides);
    return applyNodeOverrides(mergeClusterGraph(visible, clusterGraph), nodeOverrides);
  }, [tree, allocated, clusterGraph, nodeOverrides]);
  return {
    annotations,
    art,
    clusterSockets,
    jewelItems,
    jewelRadii,
    jewelSockets,
    mergedTree,
  };
}

export { useTreeScene };
export type { TreeScene, TreeSceneInput };
