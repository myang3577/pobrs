// Sprite sizes and world coordinates read clearer as literals.
/* oxlint-disable eslint/id-length, eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { loadedSprites, manifestOf, poe2Sprites, treeNode } from "../sprite-fixtures";
import type { GameAssetManifest } from "../../../backend/types";
import { drawPoe2ClassArt } from "./class-art";
import { recordingCanvas } from "../recording-canvas";

const SIZE = { height: 600, width: 800 };

describe(drawPoe2ClassArt, () => {
  it("draws BGTreeActive rotated toward the active class start before BGTree", () => {
    const sprites = poe2Sprites();
    const manifest: GameAssetManifest = manifestOf("poe2", {
      ...sprites,
      groupBackground: {
        ...sprites["groupBackground"],
        BGTreeActive: { h: 2000, sheet: "tree/group-background.webp", w: 2000, x: 2000, y: 0 },
      },
    });
    const startNode = treeNode(3, { kind: "start", name: "RANGER", x: 1000, y: 0 });
    const canvas = recordingCanvas();
    drawPoe2ClassArt(canvas.context, loadedSprites(manifest), {
      allocated: new Set([3]),
      className: "Ranger",
      graph: {
        class_backgrounds: [
          {
            class_name: "Ranger",
            height: 1500,
            image: "classRanger:Class0",
            width: 1500,
            x: 0,
            y: 0,
          },
        ],
        edges: [],
        nodes: [startNode],
        version: "1_0",
      },
      nodeById: new Map([[3, startNode]]),
      size: SIZE,
      view: { offsetX: 400, offsetY: 300, scale: 0.1 },
    });

    expect(canvas.images.map((call) => [call.src, call.sx])).toStrictEqual([
      ["tree/background-ranger.webp", 0],
      ["tree/group-background.webp", 2000],
      ["tree/group-background.webp", 0],
    ]);
    const [, activeCall] = canvas.images;
    expect(activeCall?.rotation).toBeCloseTo(Math.PI / 2);
    expect(activeCall?.dw).toBeCloseTo(4000 * 0.1);
  });
});
