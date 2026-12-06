import { resolveUiIconUrl, useAssetManifest } from "./resolvers/asset-context-state";
import type { JSX } from "react";
import { SpriteIcon } from "./SpriteIcon";
import { resolveGemIcon } from "./resolvers/gem-art";

const DEFAULT_GEM_ICON_SIZE = 20;

interface GemIconProps {
  readonly nameSpec: string;
  readonly skillId?: string | undefined;
  readonly size?: number | undefined;
}

/** Renders a PoE 2 gem icon tile (`aria-hidden="true"`), or nothing when unavailable. */
function GemIcon({
  nameSpec,
  skillId,
  size = DEFAULT_GEM_ICON_SIZE,
}: GemIconProps): JSX.Element | undefined {
  const { game, manifest } = useAssetManifest();
  const rect = resolveGemIcon(manifest, nameSpec, skillId);
  if (rect === undefined) {
    return undefined;
  }
  const frameUrl = resolveUiIconUrl(game, manifest, "skillpanelskilliconframe");
  return (
    <span className="gem-art-tile" aria-hidden="true">
      <SpriteIcon game={game} rect={rect} width={size} className="gem-art-sprite" />
      {frameUrl !== undefined && (
        <img className="gem-art-frame" src={frameUrl} width={size} height={size} alt="" />
      )}
    </span>
  );
}

export { GemIcon };
