// Tree positions and scales read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The fake image implements only the parts of the DOM type that the drawing code reads.
/* oxlint-disable typescript/no-unsafe-type-assertion */

import type { GameAssetManifest, TreeNodeView } from "../../backend/types";
import { afterEach, describe, expect, it, vi } from "vitest";
import { manifestOf, poe2Sprites, treeNode } from "./sprite-fixtures";
import type { RecordingCanvas } from "./recording-canvas";
import { drawTree } from "../../tree/draw/scene/tree-draw";
import { recordingCanvas } from "./recording-canvas";
import { treeSpritesFor } from "./sprite-art";
import { withPoe2Tree05 } from "./version-fixtures";

/** A `PoE` 2 manifest with the art of the `0_5` and the `1_0` trees. */
function twoVersionManifest(): GameAssetManifest {
  return withPoe2Tree05(manifestOf("poe2", poe2Sprites()));
}

function loadedImage(src: string): HTMLImageElement {
  return { naturalHeight: 64, naturalWidth: 64, src } as unknown as HTMLImageElement;
}

/** The `Path2D` methods that the edge pass calls. Node has no `Path2D`. */
class EdgePath {
  arc = (): void => undefined;
  lineTo = (): void => undefined;
  moveTo = (): void => undefined;
}

afterEach(() => {
  vi.unstubAllGlobals();
});

function drawVersion(version: string, node: TreeNodeView): RecordingCanvas {
  vi.stubGlobal("Path2D", EdgePath);
  const canvas = recordingCanvas();
  drawTree(canvas.context, {
    allocated: new Set([node.id]),
    clusterSockets: new Set(),
    game: "poe2",
    graph: { edges: [], nodes: [node], version },
    hoverId: undefined,
    jewelRadii: new Map(),
    matches: new Set(),
    nodeById: new Map([[node.id, node]]),
    path: new Set(),
    pathStart: undefined,
    size: { height: 600, width: 800 },
    sprites: treeSpritesFor("poe2", twoVersionManifest(), version, loadedImage),
    view: { offsetX: 400, offsetY: 300, scale: 0.5 },
  });
  return canvas;
}

describe(treeSpritesFor, () => {
  it("picks the art of the tree version, and none for a version without art", () => {
    const manifest = twoVersionManifest();
    expect(treeSpritesFor("poe2", manifest, "0_5", loadedImage)?.art).toBe(manifest.trees["0_5"]);
    expect(treeSpritesFor("poe2", manifest, "1_0", loadedImage)?.art).toBe(manifest.trees["1_0"]);
    expect(treeSpritesFor("poe2", manifest, "0_4", loadedImage)).toBeUndefined();
    expect(treeSpritesFor("poe1", manifest, "0_5", loadedImage)).toBeUndefined();
  });

  it("draws a node of a 0.5 tree with the 0.5 sheets", () => {
    const node = treeNode(1, { icon: "Art/2DArt/SkillIcons/passives/LightningDamagenode.dds" });
    const sheets = drawVersion("0_5", node).images.map((call) => call.src);
    expect(sheets).toStrictEqual([
      "tree/arrays/skills_64_64.png",
      "tree/arrays/group-background_112_112.png",
    ]);
    const sheets1 = drawVersion("1_0", node).images.map((call) => call.src);
    expect(sheets1).toStrictEqual(["tree/frame.webp"]);
  });
});
