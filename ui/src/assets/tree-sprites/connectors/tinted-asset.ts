// Canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ArtImage } from "./connector-mip";
import type { ConnectorAsset } from "./connector-art";
import type { Tint } from "../tint";
import { drawTinted } from "../tint";
import { mipPart } from "./connector-mip";

/** A connector asset whose art can be a canvas, such as a tinted copy. */
type DrawnAsset = Omit<ConnectorAsset, "image"> & { readonly image: ArtImage };

/**
 * Draws the asset with the tint: once, or once for each layer of the tinted art. The tint applies
 * to the smaller copy that the connector draws from at `size` pixels, so tinted art stays as small
 * as it draws.
 */
function drawAsset(
  ctx: CanvasRenderingContext2D,
  input: {
    readonly asset: ConnectorAsset;
    readonly size: { readonly dw: number; readonly dh: number };
    readonly tint: Tint | undefined;
  },
  draw: (asset: DrawnAsset) => void,
): void {
  const { asset, size, tint } = input;
  if (tint === undefined) {
    draw(asset);
    return;
  }
  const part = mipPart(asset.image, asset, { ...size, dx: 0, dy: 0 });
  drawTinted(ctx, { image: part.source, rect: part.rect, tint }, (image, rect) => {
    draw({ ...asset, ...rect, image });
  });
}

export { drawAsset };
export type { DrawnAsset };
