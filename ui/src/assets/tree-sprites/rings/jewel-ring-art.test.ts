// Tree positions, scales, and sprite sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Sprite rectangles use the `w` and `h` names of the Rust JSON contract.
/* oxlint-disable eslint/id-length */

// A ternary picks one of two fixture values more clearly than a branch.
/* oxlint-disable eslint/no-ternary */

// Manifests are mutable test values that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { RING_SPEED, RING_TURN, SOCKETED_RING_ALPHA, drawJewelRingArt } from "./jewel-ring-art";
import { afterEach, describe, expect, it, vi } from "vitest";
import { loadedSprites, manifestOf, treeNode } from "../sprite-fixtures";
import { recordingCanvas, stubCanvasDocument } from "../recording-canvas";
import type { GameAssetManifest } from "../../../backend/types";
import type { RingScene } from "./jewel-ring-art";

afterEach(() => {
  vi.unstubAllGlobals();
});

const SCALE = 0.5;
const SOCKET = treeNode(1, { kind: "socket" });
const RING_PATH = "art/textures/interface/2d/2dart/uiimages/ingame/";

/** Ten seconds after the start. Upstream then turns the rings by 0.7 * 10000 * 0.00003 rad. */
const CLOCK = 10_000;
const TURNED = RING_TURN * CLOCK * RING_SPEED;

function sceneOf(jewel?: string): RingScene {
  return {
    nodeById: new Map([[SOCKET.id, SOCKET]]),
    ringClock: CLOCK,
    size: { height: 600, width: 800 },
    socketJewels: jewel === undefined ? undefined : new Map([[SOCKET.id, jewel]]),
    view: { offsetX: 400, offsetY: 300, scale: SCALE },
  };
}

function withUiIcons(
  manifest: GameAssetManifest,
  icons: Record<string, string>,
): GameAssetManifest {
  return { ...manifest, ui_icons: { ...manifest.ui_icons, ...icons } };
}

const POE1 = withUiIcons(manifestOf("poe1", {}), {
  PassiveSkillScreenTemplarJewelCircle1: "ui/tree/PassiveSkillScreenTemplarJewelCircle1.png",
  PassiveSkillScreenTemplarJewelCircle2: "ui/tree/PassiveSkillScreenTemplarJewelCircle2.png",
  ring: "ui/ring.png",
});

const POE2 = manifestOf("poe2", {
  legion: {
    [`${RING_PATH}passiveskillscreenkalguuranjewelcircle1.dds`]: {
      h: 562,
      sheet: "tree/arrays/legion_572_572_0.png",
      w: 562,
      x: 0,
      y: 0,
    },
    [`${RING_PATH}passiveskillscreenkalguuranjewelcircle2.dds`]: {
      h: 562,
      sheet: "tree/arrays/legion_572_572_0.png",
      w: 562,
      x: 572,
      y: 0,
    },
  },
});

const SOCKETED = { hovered: false, inner: 0, nodeId: SOCKET.id, outer: 1800 };
const HOVERED = {
  color: "#bb6600",
  hovered: true,
  inner: 0,
  nodeId: SOCKET.id,
  outer: 960,
} as const;

describe(drawJewelRingArt, () => {
  it("draws the conqueror rings of a PoE 1 timeless jewel turned both ways at the outer radius", () => {
    const canvas = recordingCanvas();
    const plain = drawJewelRingArt(
      canvas.context,
      loadedSprites(POE1),
      [SOCKETED],
      sceneOf("Militant Faith\nTimeless Jewel"),
    );

    expect(plain).toStrictEqual([]);
    expect(
      canvas.images.map((call) => [call.src, call.rotation, call.dw, call.dx, call.alpha]),
    ).toStrictEqual([
      ["ui/tree/PassiveSkillScreenTemplarJewelCircle1.png", -TURNED, 1800, -900, 0.7],
      ["ui/tree/PassiveSkillScreenTemplarJewelCircle2.png", TURNED, 1800, -900, 0.7],
    ]);
    expect(SOCKETED_RING_ALPHA).toBe(0.7);
    expect(TURNED).toBeCloseTo(0.21);
  });

  it("draws the rings unturned without a clock, as upstream with animations off", () => {
    const canvas = recordingCanvas();
    const scene = { ...sceneOf("Militant Faith\nTimeless Jewel"), ringClock: undefined };
    drawJewelRingArt(canvas.context, loadedSprites(POE1), [SOCKETED], scene);

    expect(canvas.images.map((call) => call.rotation === 0)).toStrictEqual([true, true]);
  });

  it("draws the PoE 2 legion ring sprites of a Kalguur jewel from their sheet", () => {
    const canvas = recordingCanvas();
    const jewel = "Heroic Tragedy\nRemembrancing 3000 songworthy deeds by the line of Vorana";
    drawJewelRingArt(canvas.context, loadedSprites(POE2), [SOCKETED], sceneOf(jewel));

    expect(
      canvas.images.map((call) => [call.src, call.sx, call.sw, call.rotation, call.dw]),
    ).toStrictEqual([
      ["tree/arrays/legion_572_572_0.png", 0, 562, -TURNED, 1800],
      ["tree/arrays/legion_572_572_0.png", 572, 562, TURNED, 1800],
    ]);
  });

  it("keeps the shaded outer and inner rings for other jewels", () => {
    const canvas = recordingCanvas();
    const ring = { ...SOCKETED, inner: 900 };
    drawJewelRingArt(canvas.context, loadedSprites(POE1), [ring], sceneOf("Cobalt Jewel"));

    expect(canvas.images.map((call) => [call.src, call.rotation, call.dw])).toStrictEqual([
      ["ui/ShadedOuterRing.png", -TURNED, 1800],
      ["ui/ShadedInnerRing.png", -TURNED, 900 * SCALE * 2 * 1.06],
    ]);
  });

  it("draws a ring of the radius preview as `ring.png` in the color of the radius", () => {
    const made = stubCanvasDocument();
    const canvas = recordingCanvas();
    const plain = drawJewelRingArt(canvas.context, loadedSprites(POE1), [HOVERED], sceneOf());

    expect(plain).toStrictEqual([]);
    const [silhouette, color] = made;

    expect(canvas.images.map((call) => [call.composite, call.dw, call.dx])).toStrictEqual([
      ["source-over", 960, -80],
      ["lighter", 960, -80],
    ]);
    expect(silhouette?.recording.images.map((call) => call.src)).toStrictEqual(["ui/ring.png"]);
    expect(color?.recording.rects.at(-1)).toStrictEqual({
      composite: "multiply",
      fill: "#bb6600",
    });
  });

  it("returns the rings without art, which the caller draws as outlines", () => {
    const canvas = recordingCanvas();
    const sprites = loadedSprites(manifestOf("poe1", {}), new Set(["ui/ShadedOuterRing.png"]));
    const plain = drawJewelRingArt(canvas.context, sprites, [HOVERED, SOCKETED], sceneOf());

    expect(plain).toStrictEqual([HOVERED, SOCKETED]);
    expect(canvas.images).toStrictEqual([]);
  });
});
