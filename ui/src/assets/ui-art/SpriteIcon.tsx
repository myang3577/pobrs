// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { CSSProperties, JSX } from "react";
import type { Game, SpriteRect } from "../../backend/types";
import { contextAssetVersion, useAssetManifest } from "./resolvers/asset-context-state";
import { assetUrl } from "../asset-url";
import { useMemo } from "react";

const ZERO = 0;

interface SpriteIconProps {
  readonly game: Game;
  readonly rect: SpriteRect | undefined;
  /** Optional version token for cache busting. Defaults to the active manifest version. */
  readonly version?: string | undefined;
  /** Target rendered width in CSS pixels. */
  readonly width: number;
  /** Target rendered height in CSS pixels. Defaults to `width`. */
  readonly height?: number | undefined;
  readonly className?: string | undefined;
}

function spriteOuterClass(className: string | undefined): string {
  if (className === undefined) {
    return "sprite-icon";
  }
  return `sprite-icon ${className}`;
}

interface CropStyleArgs {
  readonly game: Game;
  readonly rect: SpriteRect | undefined;
  readonly targetHeight: number;
  readonly version: string | undefined;
  readonly width: number;
}

function buildCropStyle({
  game,
  rect,
  targetHeight,
  version,
  width,
}: CropStyleArgs): CSSProperties | undefined {
  if (rect === undefined || rect.w <= ZERO || rect.h <= ZERO) {
    return undefined;
  }
  const scaleX = width / rect.w;
  const scaleY = targetHeight / rect.h;
  const url = assetUrl(game, rect.sheet, version);
  return {
    backgroundImage: `url("${url}")`,
    backgroundPosition: `-${rect.x}px -${rect.y}px`,
    backgroundRepeat: "no-repeat",
    backgroundSize: "auto",
    height: rect.h,
    transform: `scale(${scaleX}, ${scaleY})`,
    transformOrigin: "top left",
    width: rect.w,
  };
}

/**
 * Renders a cropped `SpriteRect` from an exported sprite sheet at `width x height` CSS pixels.
 *
 * Uses `background-size: auto` at native sprite dimensions scaled via `transform: scale(...)` so
 * cropping stays exact without requiring natural sheet dimensions ahead of time.
 */
function SpriteIcon({
  game,
  rect,
  version,
  width,
  height,
  className,
}: SpriteIconProps): JSX.Element | undefined {
  const assets = useAssetManifest();
  const resolvedVersion = version ?? contextAssetVersion(assets);
  const targetHeight = height ?? width;
  const outerStyle = useMemo<CSSProperties>(
    () => ({ height: targetHeight, width }),
    [targetHeight, width],
  );
  const cropStyle = useMemo(
    () => buildCropStyle({ game, rect, targetHeight, version: resolvedVersion, width }),
    [game, rect, resolvedVersion, targetHeight, width],
  );

  if (cropStyle === undefined) {
    return undefined;
  }
  return (
    <span className={spriteOuterClass(className)} style={outerStyle} aria-hidden="true">
      <span className="sprite-icon-crop" style={cropStyle} />
    </span>
  );
}

export { SpriteIcon };
