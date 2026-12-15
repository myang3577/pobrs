// Coordinates, angles, and sprite dimensions read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Scenes and canvases are mutable test values that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Tree nodes outside an ascendancy have a null ascendancy name, as the IPC payload has.

import type {
  GameAssetManifest,
  TreeArcView,
  TreeGraphView,
  TreeNodeView,
} from "../../../backend/types";
import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { arcSegments, drawConnectorSprite, orbitRotationForSegment } from "./connector-draw";
import {
  connectorState,
  orbitConnectorAsset,
  orbitIndexForRadius,
  straightConnectorAsset,
} from "./connector-art";
import { lineRect, poe1ConnectorManifest } from "./connector-fixtures";
import { loadedSprites, manifestOf, poe1Sprites, poe2Sprites, treeNode } from "../sprite-fixtures";
import { drawTree } from "../../../tree/draw/scene/tree-draw";
import { recordingCanvas } from "../recording-canvas";

const SIZE = { height: 600, width: 800 };
const VIEW = { offsetX: 400, offsetY: 300, scale: 0.5 };

class RecordingPath2D {
  static all: RecordingPath2D[] = [];
  lines = 0;
  arcs = 0;

  constructor() {
    RecordingPath2D.all.push(this);
  }

  moveTo = (): void => undefined;
  lineTo = (): void => {
    this.lines += 1;
  };
  arc = (): void => {
    this.arcs += 1;
  };
}

beforeEach(() => {
  RecordingPath2D.all = [];
  vi.stubGlobal("Path2D", RecordingPath2D);
});

afterEach(() => {
  vi.unstubAllGlobals();
});

function poe2ConnectorManifest(): GameAssetManifest {
  const base = manifestOf("poe2", poe2Sprites());
  return {
    ...base,
    ui_icons: {
      ...base.ui_icons,
      CharacterAscendancyLineConnectorActive:
        "tree/orbits/CharacterAscendancy_orbit_intermediateactive0.png",
      CharacterAscendancyOrbit2Active:
        "tree/orbits/CharacterAscendancy_orbit_intermediateactive8.png",
      CharacterLineConnectorActive: "tree/orbits/Character_orbit_intermediateactive0.png",
      CharacterLineConnectorIntermediate: "tree/orbits/Character_orbit_intermediate0.png",
      CharacterLineConnectorNormal: "tree/orbits/Character_orbit_normal0.png",
      CharacterOrbit2Normal: "tree/orbits/Character_orbit_normal8.png",
      CharacterOrbit7Active: "tree/orbits/Character_orbit_intermediateactive7.png",
    },
  };
}

interface ConnectorScene {
  readonly allocated?: readonly number[];
  readonly extraEdges?: readonly (readonly [number, number])[];
  readonly extraNodes?: readonly TreeNodeView[];
  readonly path?: readonly number[];
  readonly refund?: readonly number[];
  readonly weaponSet1?: readonly number[];
  readonly pending?: ReadonlySet<string>;
}

function ascendancyNode(id: number, name: string, x: number): TreeNodeView {
  return treeNode(id, { ascendancy: true, ascendancy_name: name, x, y: 0 });
}

function drawConnectorScene(scene: ConnectorScene): ReturnType<typeof recordingCanvas> {
  const canvas = recordingCanvas();
  const nodes = [
    treeNode(1, { x: 0, y: -162 }),
    treeNode(2, { x: 162, y: 0 }),
    treeNode(3, { x: 320, y: 0 }),
    ...(scene.extraNodes ?? []),
  ];
  const graph: TreeGraphView = {
    arcs: [{ from: 1, radius: 162, to: 2, x: 0, y: 0 }],
    edges: [[1, 2], [2, 3], ...(scene.extraEdges ?? [])],
    nodes,
    version: "t",
  };
  const emptyIds = new Set<number>();
  const sprites = loadedSprites(poe1ConnectorManifest(), scene.pending);
  drawTree(canvas.context, {
    allocated: new Set(scene.allocated),
    clusterSockets: emptyIds,
    game: "poe1",
    graph,
    hoverId: undefined,
    jewelRadii: new Map(),
    matches: emptyIds,
    nodeById: new Map(nodes.map((node) => [node.id, node])),
    path: new Set(scene.path),
    pathStart: scene.path?.[0],
    refund: new Set(scene.refund),
    size: SIZE,
    sprites,
    view: VIEW,
    weaponSets: { set1: new Set(scene.weaponSet1), set2: emptyIds, set3: emptyIds },
  });
  return canvas;
}

describe("connector state and asset selection", () => {
  it("maps endpoint allocation flags to Active only when both ends are allocated", () => {
    expect([
      connectorState(true, true),
      connectorState(true, false),
      connectorState(false, true),
      connectorState(false, false),
    ]).toStrictEqual(["Active", "Normal", "Normal", "Normal"]);
  });

  it("maps orbit radii to 1-based orbit indices for PoE 1 and PoE 2", () => {
    expect([orbitIndexForRadius("poe1", 82), orbitIndexForRadius("poe1", 846)]).toStrictEqual([
      1, 6,
    ]);
    expect([
      orbitIndexForRadius("poe2", 251),
      orbitIndexForRadius("poe2", 1322),
      orbitIndexForRadius("poe1", 251),
    ]).toStrictEqual([7, 9, undefined]);
  });

  it("selects PoE 1 line sheet sprites and falls back to standalone LineConnector icons", () => {
    const sprites = loadedSprites(poe1ConnectorManifest());
    const straight = straightConnectorAsset(sprites, "Active", "Character");
    const orbit = orbitConnectorAsset(sprites, {
      art: "Character",
      orbit: 2,
      state: "Intermediate",
    });
    const standalone = loadedSprites({
      ...manifestOf("poe1", poe1Sprites()),
      ui_icons: { LineConnectorNormal: "ui/tree/LineConnectorNormal.png" },
    });
    expect(straight?.image.src).toBe("tree/line-3.png");
    expect([straight?.worldWidth, straight?.worldHeight]).toStrictEqual([550 * 1.33, 13 * 2.66]);
    expect([orbit?.sy, orbit?.worldWidth]).toStrictEqual([1580, 70 * 2.66]);
    expect(straightConnectorAsset(standalone, "Normal", "Character")?.image.src).toBe(
      "ui/tree/LineConnectorNormal.png",
    );
  });

  it("uses raw sprite height for PoE 1 straight connectors even when orig_h is set", () => {
    const sprites = poe1Sprites();
    sprites["line"] = {
      LineConnectorNormal: { ...lineRect([0, 562], [550, 13]), orig_h: 20, orig_w: 600 },
      Orbit2Normal: { ...lineRect([479, 1029], [70, 70]), orig_h: 80, orig_w: 80 },
    };
    const loaded = loadedSprites(manifestOf("poe1", sprites));
    const straight = straightConnectorAsset(loaded, "Normal", "Character");
    const orbit = orbitConnectorAsset(loaded, { art: "Character", orbit: 2, state: "Normal" });
    expect([straight?.worldWidth, straight?.worldHeight]).toStrictEqual([600 * 1.33, 13 * 2.66]);
    expect([orbit?.worldWidth, orbit?.worldHeight]).toStrictEqual([80 * 2.66, 80 * 2.66]);
  });

  it("selects PoE 2 main and ascendancy connector icons from ui_icons", () => {
    const sprites = loadedSprites(poe2ConnectorManifest());
    expect(straightConnectorAsset(sprites, "Normal", "Character")?.image.src).toBe(
      "tree/orbits/Character_orbit_normal0.png",
    );
    expect(straightConnectorAsset(sprites, "Active", "CharacterAscendancy")?.image.src).toBe(
      "tree/orbits/CharacterAscendancy_orbit_intermediateactive0.png",
    );
    expect(
      orbitConnectorAsset(sprites, { art: "Character", orbit: 7, state: "Active" })?.image.src,
    ).toBe("tree/orbits/Character_orbit_intermediateactive7.png");
    expect(
      orbitConnectorAsset(sprites, { art: "CharacterAscendancy", orbit: 2, state: "Active" })?.image
        .src,
    ).toBe("tree/orbits/CharacterAscendancy_orbit_intermediateactive8.png");
  });
});

describe("connector transforms and arc splitting", () => {
  it("keeps arcs up to 90 degrees as one segment and splits larger arcs into two", () => {
    const center = { x: 0, y: 0 };
    const right = { x: 100, y: 0 };
    const down = { x: 0, y: 100 };
    const obtuse = { x: -86.6, y: 50 };
    expect(arcSegments(center, right, down)).toHaveLength(1);
    const [first, second] = arcSegments(center, right, obtuse);
    expect(first?.endAngle).toBeCloseTo(Number(second?.startAngle));
  });

  it("rotates straight connectors along the edge angle and clips curved orbit wedges", () => {
    const canvas = recordingCanvas();
    const sprites = loadedSprites(poe1ConnectorManifest());
    const arc: TreeArcView = { from: 1, radius: 162, to: 2, x: 0, y: 0 };
    const straightOk = drawConnectorSprite(canvas.context, sprites, {
      arc: undefined,
      art: "Character",
      ends: { from: { x: 0, y: 0 }, to: { x: 0, y: 100 } },
      state: "Normal",
      view: VIEW,
    });
    const arcOk = drawConnectorSprite(canvas.context, sprites, {
      arc,
      art: "Character",
      ends: { from: { x: 400, y: 300 - 81 }, to: { x: 400 + 81, y: 300 } },
      state: "Active",
      view: VIEW,
    });
    expect([straightOk, arcOk]).toStrictEqual([true, true]);
    expect(canvas.images[0]?.rotation).toBeCloseTo(Math.PI / 2);
    expect(canvas.clips).toHaveLength(1);
    expect(canvas.images[1]?.rotation).toBeCloseTo(
      orbitRotationForSegment({ endAngle: 0, startAngle: -Math.PI / 2 }),
    );
  });
});

describe("tree edge sprite pass and stroke fallback", () => {
  it("draws loaded curved and straight connector sprites using edge allocation states", () => {
    const canvas = drawConnectorScene({ allocated: [1, 2] });
    const lineCalls = canvas.images.filter((call) => call.src === "tree/line-3.png");
    expect(lineCalls).toHaveLength(2);
    // Frontier edge (2, 3) is Normal (sy=562); allocated (1, 2) is Active (orbit, sy=479).
    expect(lineCalls.map((call) => call.sy)).toStrictEqual([562, 479]);
    expect(RecordingPath2D.all.reduce((sum, path) => sum + path.lines + path.arcs, 0)).toBe(0);
  });

  it("falls back to canvas strokes when connector sheets are pending", () => {
    const canvas = drawConnectorScene({ allocated: [1], pending: new Set(["tree/line-3.png"]) });
    const lineCalls = canvas.images.filter((call) => call.src === "tree/line-3.png");
    expect(lineCalls).toHaveLength(0);
    expect(RecordingPath2D.all.reduce((sum, path) => sum + path.lines, 0)).toBe(1);
    expect(RecordingPath2D.all.reduce((sum, path) => sum + path.arcs, 0)).toBe(1);
  });

  it("draws Intermediate sprites for hovered paths and stroke fallbacks for weapon sets and refunds", () => {
    const previewCanvas = drawConnectorScene({ allocated: [1], path: [2, 3] });
    const pendingPreview = drawConnectorScene({
      allocated: [1],
      path: [2, 3],
      pending: new Set(["tree/line-3.png"]),
    });
    const weaponCanvas = drawConnectorScene({ allocated: [1, 2], weaponSet1: [1, 2] });
    const refundCanvas = drawConnectorScene({ allocated: [1, 2], refund: [2] });
    expect(
      previewCanvas.images.filter((call) => call.src === "tree/line-3.png").map((call) => call.sy),
    ).toStrictEqual([1580, 1112]);
    expect(pendingPreview.images.filter((call) => call.src === "tree/line-3.png")).toHaveLength(0);
    expect(weaponCanvas.images.filter((call) => call.src === "tree/line-3.png")).toHaveLength(1);
    expect(refundCanvas.images.filter((call) => call.src === "tree/line-3.png")).toHaveLength(1);
  });

  it("skips drawing cross-ascendancy edges while still drawing intra-ascendancy edges", () => {
    const canvas = drawConnectorScene({
      allocated: [1, 10, 11],
      extraEdges: [
        [1, 10],
        [10, 11],
        [11, 12],
      ],
      extraNodes: [
        { ...ascendancyNode(10, "Juggernaut", 500), kind: "start" },
        ascendancyNode(11, "Juggernaut", 620),
        ascendancyNode(12, "Berserker", 700),
      ],
    });
    // Draws main-tree edges (1-2, 2-3) and intra-ascendancy (10-11), but skips (1-10) and (11-12).
    expect(canvas.images.filter((call) => call.src === "tree/line-3.png")).toHaveLength(3);
  });
});
