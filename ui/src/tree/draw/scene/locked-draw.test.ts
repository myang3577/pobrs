// Tree positions and node ids read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Scenes and canvases are mutable test values that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { loadedSprites, treeNode } from "../../../assets/tree-sprites/sprite-fixtures";
import type { DrawState } from "./tree-draw";
import type { TreeGraphView } from "../../../backend/types";
import { drawTree } from "./tree-draw";
import { drawTreeOverlay } from "./tree-layers";
import { poe1ConnectorManifest } from "../../../assets/tree-sprites/connectors/connector-fixtures";
import { recordingCanvas } from "../../../assets/tree-sprites/recording-canvas";
import { stubPath2D } from "../../../testing/fake-canvas";

beforeEach(stubPath2D);

afterEach(() => {
  vi.unstubAllGlobals();
});

/** Node 3 is locked: its unlock node 9 is unallocated. */
const GRAPH: TreeGraphView = {
  edges: [
    [1, 2],
    [2, 3],
  ],
  nodes: [
    treeNode(1, { x: 0 }),
    treeNode(2, { x: 100 }),
    treeNode(3, { unlock_nodes: [9], x: 200 }),
  ],
  version: "1_0",
};

function stateOf(marks: Partial<DrawState> = {}): DrawState {
  return {
    allocated: new Set([1]),
    clusterSockets: new Set(),
    game: "poe2",
    graph: GRAPH,
    hoverId: undefined,
    jewelRadii: new Map(),
    locked: new Set([3]),
    matches: new Set(),
    nodeById: new Map(GRAPH.nodes.map((node) => [node.id, node])),
    path: new Set(),
    pathStart: undefined,
    size: { height: 600, width: 800 },
    sprites: loadedSprites(poe1ConnectorManifest()),
    view: { offsetX: 400, offsetY: 300, scale: 0.5 },
    ...marks,
  };
}

function sheets(canvas: ReturnType<typeof recordingCanvas>): readonly string[] {
  return canvas.images.map((call) => call.src);
}

describe("nodes with an unmet unlock constraint", () => {
  it("draw no art and no connector, as upstream", () => {
    const canvas = recordingCanvas();
    drawTree(canvas.context, stateOf());
    const frames = sheets(canvas).filter((src) => src === "tree/frame-3.png");
    const connectors = sheets(canvas).filter((src) => src === "tree/line-3.png");
    expect([frames.length, connectors.length]).toStrictEqual([2, 1]);
    const unlocked = recordingCanvas();
    drawTree(unlocked.context, stateOf({ locked: new Set() }));
    expect(sheets(unlocked).filter((src) => src === "tree/frame-3.png")).toHaveLength(3);
  });

  it("are not drawn again by the hover overlay, nor their path edges", () => {
    const marks = { hoverId: 3, path: new Set([2, 3]), pathStart: 2 };
    function frames(locked: ReadonlySet<number>): readonly number[] {
      const canvas = recordingCanvas();
      drawTreeOverlay(canvas.context, stateOf({ ...marks, locked }));
      return [
        sheets(canvas).filter((src) => src === "tree/frame-3.png").length,
        sheets(canvas).filter((src) => src === "tree/line-3.png").length,
      ];
    }
    expect(frames(new Set([3]))).toStrictEqual([2, 1]);
    expect(frames(new Set())).toStrictEqual([3, 2]);
  });
});
