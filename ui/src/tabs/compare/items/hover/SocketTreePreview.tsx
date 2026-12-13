// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The canvas is a small local component of the preview.
/* oxlint-disable react/no-multi-comp */

import type { BuildView, TreeGraphView } from "../../../../backend/types";
import { useMemo, useRef } from "react";
import type { JSX } from "react";
import { TreeArtContext } from "../../../../assets/tree-sprites/tree-art";
import type { TreeScene } from "../../../../tree/draw/scene/use-tree-scene";
import type { Workbench } from "../../../../state/use-workbench";
import { centerOn } from "../../../../tree/tree-geometry";
import { useTreeDrawing } from "../../../../tree/use-tree-drawing";
import { useTreeScene } from "../../../../tree/draw/scene/use-tree-scene";

interface SocketTreePreviewProps {
  /** The active build, whose tree shows. */
  readonly build: BuildView;
  readonly workbench: Workbench;
  /** Node ID of the jewel socket at the center. */
  readonly socket: number;
}

/** The size of upstream's viewer box. */
const SIZE = { height: 250, width: 250 } as const;
/** Pixels for each tree unit: the box shows about the large jewel radius around the socket. */
const SCALE = 0.1;
const NO_NODES: readonly number[] = [];
const NO_MATCHES: ReadonlySet<number> = new Set();

interface SocketCanvasProps {
  readonly build: BuildView;
  readonly scene: TreeScene;
  readonly tree: TreeGraphView;
  readonly socket: number;
}

function SocketCanvas({ build, scene, tree, socket }: SocketCanvasProps): JSX.Element {
  const canvasRef = useRef<HTMLCanvasElement>(null);
  const view = useMemo(() => {
    const node = tree.nodes.find((entry) => entry.id === socket);
    return centerOn({ offsetX: 0, offsetY: 0, scale: SCALE }, node ?? { x: 0, y: 0 }, SIZE);
  }, [tree, socket]);
  useTreeDrawing(canvasRef, {
    allocated: build.allocated_nodes,
    annotations: scene.annotations,
    clusterSockets: scene.clusterSockets,
    currentMatchId: undefined,
    game: build.game,
    hoverId: socket,
    jewelRadii: scene.jewelRadii,
    matches: NO_MATCHES,
    path: NO_NODES,
    size: SIZE,
    tree,
    view,
    weaponSet1: build.weapon_set1_nodes,
    weaponSet2: build.weapon_set2_nodes,
  });
  return (
    <canvas
      ref={canvasRef}
      className="socket-tree-preview"
      role="img"
      aria-label="Passive tree around the socket"
    />
  );
}

/** The passive tree of the active build around a jewel socket (`itemSlotHelper.DrawViewer`). */
function SocketTreePreview({
  build,
  workbench,
  socket,
}: SocketTreePreviewProps): JSX.Element | undefined {
  const scene = useTreeScene({
    allocated: build.allocated_nodes,
    ascendancyName: build.ascend_class_name,
    assetManifest: workbench.assetManifest,
    assetRevision: workbench.assetRevision,
    className: build.class_name,
    clusterGraph: build.cluster_graph,
    game: build.game,
    jewelItems: build.jewel_items,
    jewelSockets: build.jewel_sockets,
    nodeOverrides: build.node_overrides,
    tree: workbench.tree,
    treeAnnotations: build.tree_annotations,
  });
  const tree = scene.mergedTree;
  if (tree === undefined) {
    return undefined;
  }
  return (
    <TreeArtContext value={scene.art}>
      <SocketCanvas build={build} scene={scene} tree={tree} socket={socket} />
    </TreeArtContext>
  );
}

export { SocketTreePreview };
