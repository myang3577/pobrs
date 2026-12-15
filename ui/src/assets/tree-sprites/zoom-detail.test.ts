// Tree positions, scales, and sprite sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Scenes and canvases are mutable test values that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { loadedSprites, manifestOf, poe1Sprites, treeNode } from "./sprite-fixtures";
import type { RecordingCanvas } from "./recording-canvas";
import type { TreeGraphView } from "../../backend/types";
import { drawTree } from "../../tree/draw/scene/tree-draw";
import { poe1ConnectorManifest } from "./connectors/connector-fixtures";
import { recordingCanvas } from "./recording-canvas";

const SIZE = { height: 600, width: 800 };
const ICON = "Art/2DArt/SkillIcons/passives/2handeddamage.png";
const LINE_SHEET = "tree/line-3.png";

/** Counts the orbit arcs and straight lines that the edges add to stroke paths. */
const strokes = { arcs: 0, lines: 0 };

class CountingPath2D {
  moveTo = (): void => undefined;
  lineTo = (): void => {
    strokes.lines += 1;
  };
  arc = (): void => {
    strokes.arcs += 1;
  };
}

beforeEach(() => {
  strokes.arcs = 0;
  strokes.lines = 0;
  vi.stubGlobal("Path2D", CountingPath2D);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

interface Scene {
  readonly graph: TreeGraphView;
  readonly allocated: readonly number[];
  readonly path?: readonly number[] | undefined;
  readonly scale: number;
  readonly manifest: ReturnType<typeof manifestOf>;
}

function draw(scene: Scene): RecordingCanvas {
  const canvas = recordingCanvas();
  const { graph } = scene;
  drawTree(canvas.context, {
    allocated: new Set(scene.allocated),
    clusterSockets: new Set(),
    game: "poe1",
    graph,
    hoverId: undefined,
    jewelRadii: new Map(),
    matches: new Set(),
    nodeById: new Map(graph.nodes.map((node) => [node.id, node])),
    path: new Set(scene.path),
    pathStart: scene.path?.[0],
    size: SIZE,
    sprites: loadedSprites(scene.manifest),
    view: { offsetX: 400, offsetY: 300, scale: scene.scale },
  });
  return canvas;
}

/** An orbit edge from node 1 to node 2, and a straight edge from node 2 to node 3. */
const CONNECTED: TreeGraphView = {
  arcs: [{ from: 1, radius: 162, to: 2, x: 0, y: 0 }],
  edges: [
    [1, 2],
    [2, 3],
  ],
  nodes: [treeNode(1, { x: 0, y: -162 }), treeNode(2, { x: 162, y: 0 }), treeNode(3, { x: 320 })],
  version: "t",
};

function connectorScene(scale: number, path?: readonly number[]): Scene {
  return { allocated: [1, 2], graph: CONNECTED, manifest: poe1ConnectorManifest(), path, scale };
}

function lineSprites(canvas: RecordingCanvas): number {
  return canvas.images.filter((call) => call.src === LINE_SHEET).length;
}

describe("connector level of detail", () => {
  it("draws connector sprites when zoomed out, as upstream does at every zoom", () => {
    const canvas = draw(connectorScene(0.03));
    expect(lineSprites(canvas)).toBe(2);
    expect(strokes).toStrictEqual({ arcs: 0, lines: 0 });
  });

  it("draws the previewed path with the intermediate sprite when zoomed out", () => {
    const canvas = draw(connectorScene(0.03, [3]));
    const intermediate = canvas.images.filter((call) => call.sy === 1112);
    expect(intermediate.map((call) => call.src)).toStrictEqual([LINE_SHEET]);
    expect(strokes).toStrictEqual({ arcs: 0, lines: 0 });
  });

  it("draws connector sprites and clips the orbit when zoomed in", () => {
    const canvas = draw(connectorScene(0.18));
    expect(lineSprites(canvas)).toBe(2);
    expect(canvas.clips).toHaveLength(1);
    expect(strokes).toStrictEqual({ arcs: 0, lines: 0 });
  });
});

describe("node icon level of detail", () => {
  const single: TreeGraphView = { edges: [], nodes: [treeNode(1, { icon: ICON })], version: "t" };
  const manifest = manifestOf("poe1", poe1Sprites());

  it("draws a small framed icon inset and without a clip", () => {
    const canvas = draw({ allocated: [1], graph: single, manifest, scale: 0.2 });
    const [icon, frame] = canvas.images;
    expect(canvas.clips).toHaveLength(0);
    // 26 sprite pixels are 26 * 2.66 tree units: a radius of 6.9 pixels at scale 0.2.
    expect(icon?.dw).toBeCloseTo(26 * 2.66 * 0.2 * 0.84);
    expect(frame?.src).toBe("tree/frame-3.png");
  });

  it("clips an icon of 10 pixels radius or more to its circle", () => {
    // A radius of 10 pixels is 20 / (26 * 2.66) scale.
    const canvas = draw({ allocated: [1], graph: single, manifest, scale: 20 / (26 * 2.66) });
    expect(canvas.clips).toHaveLength(1);
    expect(canvas.images[0]?.dw).toBeCloseTo(20);
  });
});
