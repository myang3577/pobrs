// Tree positions and node ids read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Draw states hold mutable sets that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { describe, expect, it } from "vitest";
import { hoveredNameNodes, nodeArtInput } from "./node-pass";
import { loadedSprites, manifestOf, poe2Sprites, treeNode } from "../sprite-fixtures";
import type { DrawState } from "../../../tree/draw/scene/tree-draw";
import type { Game } from "../../../backend/types";
import { UNSEEN_PATH_ID } from "../../../tree/path/locked-nodes";
import { drawTreeOverlay } from "../../../tree/draw/scene/tree-layers";
import { recordingCanvas } from "../recording-canvas";

const ICON = "Art/2DArt/SkillIcons/passives/LightningDamagenode.png";
const NODES = [
  treeNode(1, { icon: ICON, name: "Shock Chance", x: -100 }),
  treeNode(2, { icon: ICON, name: "Shock Chance", x: 100 }),
  treeNode(3, { icon: ICON, name: "Lightning Damage", x: 0 }),
  treeNode(4, { icon: ICON, name: "Lightning Damage", x: 0, y: 100 }),
];

function stateOf(game: Game, hoverId?: number): DrawState {
  return {
    allocated: new Set([3]),
    clusterSockets: new Set(),
    game,
    graph: { edges: [], nodes: NODES, version: "1_0" },
    hoverId,
    jewelRadii: new Map(),
    matches: new Set(),
    nodeById: new Map(NODES.map((node) => [node.id, node])),
    path: new Set(),
    pathStart: undefined,
    size: { height: 600, width: 800 },
    sprites: loadedSprites(manifestOf("poe2", poe2Sprites())),
    view: { offsetX: 400, offsetY: 300, scale: 0.5 },
  };
}

function fullIcons(state: DrawState): readonly number[] {
  return NODES.filter((node) => nodeArtInput(state, node).fullIcon).map((node) => node.id);
}

describe(nodeArtInput, () => {
  it("draws the icons of the allocated nodes and of the nodes named as the hover in full", () => {
    expect(fullIcons(stateOf("poe2"))).toStrictEqual([3]);
    expect(fullIcons(stateOf("poe2", 1))).toStrictEqual([1, 2, 3]);
    expect(fullIcons(stateOf("poe2", 4))).toStrictEqual([3, 4]);
  });
});

describe("frame tint", () => {
  it("draws green the frames of the nodes that the hovered Unseen Path unlocks", () => {
    const oracle = treeNode(5, { unlock_nodes: [UNSEEN_PATH_ID] });
    const tinted = { ...stateOf("poe2"), unseenPathTint: true };

    expect([
      nodeArtInput(tinted, oracle).frameTint,
      nodeArtInput(tinted, treeNode(6)).frameTint,
      nodeArtInput(stateOf("poe2"), oracle).frameTint,
    ]).toStrictEqual(["brightGreen", undefined, undefined]);
  });
});

describe(hoveredNameNodes, () => {
  it("lists the PoE 2 nodes with the name of the hovered node", () => {
    expect(hoveredNameNodes(stateOf("poe2", 2)).map((node) => node.id)).toStrictEqual([1, 2]);
    expect(hoveredNameNodes(stateOf("poe2"))).toStrictEqual([]);
  });

  it("lists none for PoE 1, whose icons do not change with the hover", () => {
    expect(hoveredNameNodes(stateOf("poe1", 2))).toStrictEqual([]);
  });

  it("makes the overlay draw the full icon on every node named as the hover", () => {
    const canvas = recordingCanvas();
    drawTreeOverlay(canvas.context, stateOf("poe2", 1));
    const icons = canvas.images.filter((call) => call.src.startsWith("tree/skills"));
    expect(icons.map((call) => call.src)).toStrictEqual(["tree/skills.webp", "tree/skills.webp"]);
  });
});
