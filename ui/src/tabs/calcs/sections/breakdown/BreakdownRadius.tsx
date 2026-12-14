import { RADIUS_PICTURE_HEIGHT, RADIUS_PICTURE_WIDTH, circleOutline } from "./radius-projection";
import {
  resolveUiIconUrl,
  useAssetManifest,
} from "../../../../assets/ui-art/resolvers/asset-context-state";
import type { JSX } from "react";

/** Radii are in tenths of a metre. */
const UNITS_PER_METRE = 10;
const METRE_DECIMALS = 1;

/** Upstream's picture of an area on the game screen (`CalcBreakdownControl:DrawRadiusVisual`). */
function BreakdownRadius({ radius }: { readonly radius: number }): JSX.Element {
  const assets = useAssetManifest();
  const guide = resolveUiIconUrl(assets, "range_guide");
  const overlay = resolveUiIconUrl(assets, "game_ui_small");
  const points = circleOutline(radius)
    .map(([x, y]) => `${x},${y}`)
    .join(" ");
  return (
    <svg
      className="breakdown-radius"
      role="img"
      aria-label={`Area of ${(radius / UNITS_PER_METRE).toFixed(METRE_DECIMALS)} metres`}
      viewBox={`0 0 ${RADIUS_PICTURE_WIDTH} ${RADIUS_PICTURE_HEIGHT}`}
      width={RADIUS_PICTURE_WIDTH}
      height={RADIUS_PICTURE_HEIGHT}
    >
      {guide !== undefined && (
        <image href={guide} width={RADIUS_PICTURE_WIDTH} height={RADIUS_PICTURE_HEIGHT} />
      )}
      <polygon points={points} fill="rgb(128 255 128 / 33%)" />
      {overlay !== undefined && (
        <image href={overlay} width={RADIUS_PICTURE_WIDTH} height={RADIUS_PICTURE_HEIGHT} />
      )}
    </svg>
  );
}

export { BreakdownRadius };
