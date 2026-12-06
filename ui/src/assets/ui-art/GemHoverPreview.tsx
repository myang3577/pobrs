import { resolveGemBackground, resolveGemIcon } from "./resolvers/gem-art";
import type { JSX } from "react";
import { SpriteIcon } from "./SpriteIcon";
import { useAssetManifest } from "./resolvers/asset-context-state";

const GEM_PREVIEW_WIDTH = 212;
const GEM_PREVIEW_HEIGHT = 112;
const GEM_PREVIEW_ICON_SIZE = 32;

interface GemHoverPreviewProps {
  readonly nameSpec: string;
  readonly skillId?: string | undefined;
}

/**
 * Renders the PoE 2 `gem_backgrounds` artwork banner for a hovered or focused gem when available.
 * Gracefully renders nothing in PoE 1 or when no matching background art is loaded.
 */
function GemHoverPreview({ nameSpec, skillId }: GemHoverPreviewProps): JSX.Element | undefined {
  const { game, manifest } = useAssetManifest();
  const bgRect = resolveGemBackground(manifest, nameSpec, skillId);
  if (bgRect === undefined) {
    return undefined;
  }
  const iconRect = resolveGemIcon(manifest, nameSpec, skillId);
  return (
    <div className="gem-hover-preview" aria-hidden="true">
      <SpriteIcon
        game={game}
        rect={bgRect}
        width={GEM_PREVIEW_WIDTH}
        height={GEM_PREVIEW_HEIGHT}
        className="gem-hover-bg"
      />
      <div className="gem-hover-caption">
        {iconRect !== undefined && (
          <SpriteIcon
            game={game}
            rect={iconRect}
            width={GEM_PREVIEW_ICON_SIZE}
            className="gem-hover-icon"
          />
        )}
        <span className="gem-hover-title">{nameSpec}</span>
      </div>
    </div>
  );
}

export { GemHoverPreview };
