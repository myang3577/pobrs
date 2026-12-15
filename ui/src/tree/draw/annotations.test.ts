// @vitest-environment jsdom

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  ANNOTATION_COLORS,
  NO_ANNOTATIONS,
  drawAnnotations,
  indexAnnotations,
} from "./annotations";
import type { Game, TreeGraphView, TreeNodeKind, TreeNodeView } from "../../backend/types";
import { describe, expect, it } from "vitest";
import type { FakeCanvas } from "../../testing/fake-canvas";
import type { PassiveTreeAnnotations } from "../../backend/tree-annotations";
import { drawTree } from "./scene/tree-draw";
import { installFakeCanvas } from "../../testing/fake-canvas";

/** A socket, a notable, and a normal node, 1000 tree units apart on the x axis. */
const KINDS: readonly TreeNodeKind[] = ["socket", "notable", "normal"];
const NODES: readonly TreeNodeView[] = KINDS.map((kind, index) => ({
  ascendancy: false,
  ascendancy_name: null,
  granted_skills: [],
  id: index + 1,
  kind,
  mastery_effects: [],
  name: `Node ${index + 1}`,
  stats: [],
  unsupported_lines: [],
  x: (index + 1) * 1000,
  y: 0,
}));
const BY_ID = new Map(NODES.map((entry) => [entry.id, entry]));

const ANNOTATIONS: PassiveTreeAnnotations = {
  anointed_nodes: [{ name: "Node 2", node_id: 2, source: "Glyph Charm" }],
  class_start_paths: [
    { distance: 1, nodes: [1, 2, 3], scales_jewel: true, socket_id: 1 },
    { distance: 4, nodes: [8, 9], scales_jewel: false, socket_id: 8 },
  ],
  jewel_radii: [
    {
      affected_nodes: [3],
      increased: false,
      inner_radius: 0,
      item_name: "Ring Eye",
      outer_radius: 960,
      socket_id: 1,
    },
  ],
  threshold_sockets: [{ attributes: ["dexterity"], socket_id: 8 }],
  timeless_nodes: [
    {
      display_name: "Ritual of Might",
      jewel_name: "Lethal Pride",
      node_id: 3,
      original_name: "Node 3",
      replaced: true,
      stats: ["+20 to Strength"],
    },
  ],
};

function draw(game: Game, hoverId?: number): FakeCanvas["rings"] {
  const canvas = installFakeCanvas();
  const graph: TreeGraphView = { edges: [], nodes: NODES, version: "t" };
  drawTree(canvas.context, {
    allocated: new Set(),
    annotations: indexAnnotations(ANNOTATIONS),
    clusterSockets: new Set(),
    game,
    graph,
    hoverId,
    jewelRadii: new Map(),
    matches: new Set(),
    nodeById: BY_ID,
    path: new Set(),
    pathStart: undefined,
    size: { height: 600, width: 800 },
    view: { offsetX: 100, offsetY: 300, scale: 0.1 },
  });
  return canvas.rings;
}

/** The x positions of the rings in `color`. */
function ringsIn(rings: Readonly<FakeCanvas["rings"]>, color: string): readonly number[] {
  return rings.filter((ring) => ring.color === color).map((ring) => ring.x);
}

describe(indexAnnotations, () => {
  it("looks up the annotations by node and socket ID", () => {
    const index = indexAnnotations(ANNOTATIONS);
    expect(index.anointed.get(2)?.source).toBe("Glyph Charm");
    expect(index.timeless.get(3)?.display_name).toBe("Ritual of Might");
    expect(index.radiusNodes.get(1)).toStrictEqual([3]);
    expect(indexAnnotations()).toBe(NO_ANNOTATIONS);
  });

  it("looks up the threshold jewels that each socket supports", () => {
    const index = indexAnnotations(ANNOTATIONS);
    expect(index.thresholds.get(8)).toStrictEqual(["dexterity"]);
    expect(index.thresholds.get(1)).toBeUndefined();
  });

  it("looks up the socket distances and the Split Personality path", () => {
    const index = indexAnnotations(ANNOTATIONS);
    expect(index.startDistance.get(8)).toBe(4);
    expect([...index.classStartNodes]).toStrictEqual([1, 2, 3]);
  });
});

describe(drawAnnotations, () => {
  it("draws an amber halo on a PoE 1 anointed node even when it is not allocated", () => {
    // Node 2 is at x = 100 + 2000 * 0.1 = 300 px.
    const rings = draw("poe1");
    expect(ringsIn(rings, ANNOTATION_COLORS.anointed)).toStrictEqual([300]);
    expect(ringsIn(rings, ANNOTATION_COLORS.instilled)).toStrictEqual([]);
  });

  it("draws a teal halo on a PoE 2 instilled node", () => {
    expect(ringsIn(draw("poe2"), ANNOTATION_COLORS.instilled)).toStrictEqual([300]);
  });

  it("rings the nodes between a Split Personality socket and the class start", () => {
    expect(ringsIn(draw("poe1"), ANNOTATION_COLORS.classStartPath)).toStrictEqual([200, 300, 400]);
  });

  it("marks a node that a timeless jewel changes", () => {
    expect(ringsIn(draw("poe1"), ANNOTATION_COLORS.timeless)).toStrictEqual([400]);
  });

  it("outlines the nodes in the radius of the hovered jewel socket only", () => {
    expect(ringsIn(draw("poe1"), ANNOTATION_COLORS.radiusNode)).toStrictEqual([]);
    expect(ringsIn(draw("poe1", 1), ANNOTATION_COLORS.radiusNode)).toStrictEqual([400]);
    expect(ringsIn(draw("poe1", 2), ANNOTATION_COLORS.radiusNode)).toStrictEqual([]);
  });

  it("draws nothing without annotations", () => {
    const canvas = installFakeCanvas();
    drawAnnotations(canvas.context, {
      game: "poe1",
      hoverId: 1,
      nodeById: BY_ID,
      size: { height: 600, width: 800 },
      view: { offsetX: 100, offsetY: 300, scale: 0.1 },
    });
    expect(canvas.rings).toStrictEqual([]);
  });
});
