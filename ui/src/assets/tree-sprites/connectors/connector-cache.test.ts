// Sprite sizes, scales, and canvas positions read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Fake canvases and contexts are mutable test values that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The fake canvas implements only what the connector caches use.
/* oxlint-disable typescript/no-unsafe-type-assertion */

import { afterEach, beforeEach, describe, expect, it, vi } from "vitest";
import { drawMipImage, refreshDeviceRatio } from "./connector-mip";
import { manifestOf, poe2Sprites } from "../sprite-fixtures";
import type { RecordingCanvas } from "../recording-canvas";
import type { TreeSprites } from "../sprite-art";
import { drawConnectorSprite } from "./connector-draw";
import { recordingCanvas } from "../recording-canvas";

/** A canvas made by the caches, with the recording of its context. */
interface FakeCanvas {
  width: number;
  height: number;
  readonly recording: RecordingCanvas;
  readonly getContext: () => CanvasRenderingContext2D;
}

const made: FakeCanvas[] = [];

function fakeCanvas(): FakeCanvas {
  const recording = recordingCanvas();
  return { getContext: () => recording.context, height: 0, recording, width: 0 };
}

beforeEach(() => {
  made.length = 0;
  vi.stubGlobal("devicePixelRatio", 1);
  refreshDeviceRatio();
  vi.stubGlobal("document", {
    createElement: (): FakeCanvas => {
      const canvas = fakeCanvas();
      made.push(canvas);
      return canvas;
    },
  });
});

afterEach(() => {
  vi.unstubAllGlobals();
});

function image(src: string, size: number): HTMLImageElement {
  return { naturalHeight: size, naturalWidth: size, src } as unknown as HTMLImageElement;
}

const ORBIT = image("tree/orbits/Character_orbit_normal8.png", 176);
const LINE = image("tree/orbits/Character_orbit_normal0.png", 160);

/** `PoE` 2 sprites whose images stay the same objects between draws, as the sheet cache does. */
const SPRITES: TreeSprites = {
  game: "poe2",
  image: (path) => [ORBIT, LINE].find((each) => each.src === path),
  manifest: {
    ...manifestOf("poe2", poe2Sprites()),
    ui_icons: { CharacterLineConnectorNormal: LINE.src, CharacterOrbit2Normal: ORBIT.src },
  },
};

/** An orbit 2 edge a quarter circle long, at overview zoom. */
function drawOverviewArc(ctx: CanvasRenderingContext2D): boolean {
  const scale = 0.05;
  return drawConnectorSprite(ctx, SPRITES, {
    arc: { from: 1, radius: 162, to: 2, x: 0, y: 0 },
    art: "Character",
    ends: { from: { x: 400, y: 300 - 162 * scale }, to: { x: 400 + 162 * scale, y: 300 } },
    state: "Normal",
    view: { offsetX: 400, offsetY: 300, scale },
  });
}

describe(drawMipImage, () => {
  it("draws a large image drawn small from a halved copy, made once", () => {
    const big = image("tree/orbits/big.png", 1024);
    const canvas = recordingCanvas();
    function draw(): void {
      drawMipImage(
        canvas.context,
        big,
        { sh: 1024, sw: 1024, sx: 0, sy: 0 },
        { dh: 30, dw: 30, dx: 0, dy: 0 },
      );
    }
    draw();
    // 1024 pixels at 30: the copy of level 5 (1/32) still has a pixel for each one drawn.
    expect(made.map((each) => each.width)).toStrictEqual([512, 256, 128, 64, 32]);
    expect(canvas.images[0]?.sw).toBe(32);
    draw();
    expect(made).toHaveLength(5);
  });

  it("draws the image itself when it draws near its size", () => {
    const canvas = recordingCanvas();
    drawMipImage(
      canvas.context,
      LINE,
      { sh: 160, sw: 160, sx: 0, sy: 0 },
      {
        dh: 100,
        dw: 100,
        dx: 0,
        dy: 0,
      },
    );
    expect([made.length, canvas.images[0]?.src]).toStrictEqual([0, LINE.src]);
  });
});

describe("zoomed-out connectors", () => {
  it("draw an orbit arc from a cached cut sector, without a clip on the tree canvas", () => {
    const canvas = recordingCanvas();
    expect(drawOverviewArc(canvas.context)).toBe(true);
    expect(canvas.clips).toHaveLength(0);
    expect(canvas.images).toHaveLength(1);
    const sectors = made.filter((each) => each.recording.clips.length > 0);
    expect(sectors).toHaveLength(1);
    const count = made.length;
    drawOverviewArc(canvas.context);
    expect(made).toHaveLength(count);
  });

  it("draw a straight connector from whole cached tiles", () => {
    const canvas = recordingCanvas();
    const drawn = drawConnectorSprite(canvas.context, SPRITES, {
      arc: undefined,
      art: "Character",
      ends: { from: { x: 0, y: 0 }, to: { x: 5, y: 0 } },
      state: "Normal",
      view: { offsetX: 0, offsetY: 0, scale: 0.05 },
    });
    expect(drawn).toBe(true);
    // The whole tile draws, squeezed to the 5 pixels of the edge, with no source rectangle.
    expect(canvas.images.map((call) => [call.sw, call.dw])).toStrictEqual([[0, 5]]);
  });
});
