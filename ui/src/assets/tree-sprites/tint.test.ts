// Sprite sizes read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Fake canvases are mutable test values that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The fake image implements only what the tint reads.
/* oxlint-disable typescript/no-unsafe-type-assertion */

import { afterEach, describe, expect, it, vi } from "vitest";
import { recordingCanvas, stubCanvasDocument } from "./recording-canvas";
import type { ArtImage } from "./connectors/connector-mip";
import type { Tint } from "./tint";
import { drawTinted } from "./tint";

afterEach(() => {
  vi.unstubAllGlobals();
});

/** The tint caches its layers by art, so each test tints its own art. */
function artOf(src: string): ArtImage {
  return { naturalHeight: 32, naturalWidth: 64, src } as unknown as ArtImage;
}
const PART = { sh: 16, sw: 40, sx: 8, sy: 4 };

/** The draws of `drawTinted`: the art, its part, and the composite of the context at the draw. */
function tintedDraws(
  art: ArtImage,
  tint?: Tint,
): readonly { readonly image: ArtImage; readonly rect: typeof PART; readonly composite: string }[] {
  const { context } = recordingCanvas();
  context.globalCompositeOperation = "source-over";
  const draws: { image: ArtImage; rect: typeof PART; composite: string }[] = [];
  drawTinted(context, { image: art, rect: PART, tint }, (image, rect) => {
    draws.push({ composite: context.globalCompositeOperation, image, rect });
  });
  expect(context.globalCompositeOperation).toBe("source-over");
  return draws;
}

describe(drawTinted, () => {
  it("draws untinted art once, as it is", () => {
    const made = stubCanvasDocument();
    const art = artOf("plain.png");

    expect(tintedDraws(art)).toStrictEqual([{ composite: "source-over", image: art, rect: PART }]);
    expect(made).toHaveLength(0);
  });

  it("fades art with one gray layer that keeps its alpha, as `^xBFBFBF`", () => {
    const made = stubCanvasDocument();
    const draws = tintedDraws(artOf("art.png"), "inactiveGray");
    const [layer] = made;

    expect(draws).toStrictEqual([
      { composite: "source-over", image: layer, rect: { sh: 16, sw: 40, sx: 0, sy: 0 } },
    ]);
    expect(layer?.recording.images.map((call) => [call.src, call.sx, call.sw])).toStrictEqual([
      ["art.png", 8, 40],
    ]);
    expect(layer?.recording.rects).toStrictEqual([
      { composite: "source-atop", fill: `rgba(0, 0, 0, ${1 - 191 / 255})` },
    ]);
  });

  it.each([
    ["brightGreen", "#00ff00"],
    ["#bb6600", "#bb6600"],
  ] as const)(
    "tints art %s with a black silhouette, then the art times %s added with `lighter`",
    (tint, fill) => {
      const made = stubCanvasDocument();
      const draws = tintedDraws(artOf(`tint-${tint}.png`), tint);
      const [silhouette, color] = made;

      expect(draws.map((draw) => [draw.composite, draw.image])).toStrictEqual([
        ["source-over", silhouette],
        ["lighter", color],
      ]);
      expect(silhouette?.recording.rects).toStrictEqual([
        { composite: "source-in", fill: "#000000" },
      ]);
      expect(color?.recording.rects).toStrictEqual([
        { composite: "source-over", fill: "#000000" },
        { composite: "multiply", fill },
      ]);
    },
  );

  it("makes the layers of a part once", () => {
    const made = stubCanvasDocument();
    const art = artOf("once.png");
    tintedDraws(art, "brightGreen");
    tintedDraws(art, "brightGreen");

    expect(made).toHaveLength(2);
  });

  it("shares the silhouette of a part between its colors", () => {
    const made = stubCanvasDocument();
    const art = artOf("colors.png");
    const small = tintedDraws(art, "#bb6600");
    const large = tintedDraws(art, "#2222cc");
    const [silhouette, smallColor, largeColor] = made;

    expect(made).toHaveLength(3);
    expect(small.map((draw) => draw.image)).toStrictEqual([silhouette, smallColor]);
    expect(large.map((draw) => draw.image)).toStrictEqual([silhouette, largeColor]);
  });
});
