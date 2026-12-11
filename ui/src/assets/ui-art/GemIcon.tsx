import { resolveUiIconUrl, useAssetManifest } from "./resolvers/asset-context-state";
import type { JSX } from "react";
import { SpriteIcon } from "./SpriteIcon";
import { resolveGemIcon } from "./resolvers/gem-art";

const DEFAULT_GEM_ICON_SIZE = 20;

interface GemIconProps {
  readonly nameSpec: string;
  readonly skillId?: string | undefined;
}

/** Renders a PoE 2 gem icon tile (`aria-hidden="true"`), or nothing when unavailable. */
function GemIcon({ nameSpec, skillId }: GemIconProps): JSX.Element | undefined {
  const assets = useAssetManifest();
  const rect = resolveGemIcon(assets.manifest, nameSpec, skillId);
  if (rect === undefined) {
    return undefined;
  }
  const frameUrl = resolveUiIconUrl(assets, "skillpanelskilliconframe");
  return (
    <span className="gem-art-tile" aria-hidden="true">
      <SpriteIcon
        game={assets.game}
        rect={rect}
        width={DEFAULT_GEM_ICON_SIZE}
        className="gem-art-sprite"
      />
      {frameUrl !== undefined && (
        <img
          className="gem-art-frame"
          src={frameUrl}
          width={DEFAULT_GEM_ICON_SIZE}
          height={DEFAULT_GEM_ICON_SIZE}
          alt=""
        />
      )}
    </span>
  );
}

export { GemIcon };
