// Sprite sizes and world coordinates read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { describe, expect, it } from "vitest";
import { loadedSprites, manifestOf, poe2Sprites } from "../sprite-fixtures";
import type { TreeImageNodeView } from "../../../backend/types";
import { drawTreeBackground } from "./backgrounds";
import { recordingCanvas } from "../recording-canvas";

const SIZE = { height: 600, width: 800 };
const PATTERN = "Art/MasteryLightningPattern.png";
const SPRITES = loadedSprites(manifestOf("poe2", poe2Sprites()));

function drawImageNodes(
  imageNodes: readonly TreeImageNodeView[],
  allocated: readonly number[],
  unseenPathHover = false,
): ReturnType<typeof recordingCanvas> {
  const canvas = recordingCanvas();
  drawTreeBackground(canvas.context, SPRITES, {
    allocated: new Set(allocated),
    graph: { edges: [], image_nodes: imageNodes, nodes: [], version: "1_0" },
    nodeById: new Map(),
    size: SIZE,
    unseenPathHover,
    view: { offsetX: 400, offsetY: 300, scale: 0.1 },
  });
  return canvas;
}

describe(drawTreeBackground, () => {
  it("draws the art of image-only nodes faintly, at the upstream size", () => {
    const canvas = drawImageNodes([{ image: PATTERN, x: 100, y: 0 }], []);
    expect(canvas.images).toHaveLength(1);
    const [art] = canvas.images;
    expect(art?.src).toBe("tree/mastery.webp");
    expect(art?.alpha).toBeCloseTo(0.15);
    expect(art?.dw).toBeCloseTo(760 * 0.1);
    expect(art?.dx).toBeCloseTo(400 + 10 - 38);
  });

  it("hides the art of an image-only node until its unlock nodes are allocated", () => {
    const oracle = { image: PATTERN, unlock_nodes: [5571, 7], x: 0, y: 0 };
    expect(drawImageNodes([oracle], [5571]).images).toHaveLength(0);
    expect(drawImageNodes([oracle], [5571, 7]).images).toHaveLength(1);
  });

  it("shows the art that the Unseen Path unlocks first while the pointer is on it", () => {
    const oracle = { image: PATTERN, unlock_nodes: [5571], x: 0, y: 0 };
    const other = { image: PATTERN, unlock_nodes: [7, 5571], x: 0, y: 0 };
    expect(drawImageNodes([oracle, other], [], true).images).toHaveLength(1);
  });
});
