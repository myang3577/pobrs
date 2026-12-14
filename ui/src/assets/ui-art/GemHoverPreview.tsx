// The hover card and its optional art banner are one unit.
/* oxlint-disable react/no-multi-comp */

import type { JSX, ReactNode } from "react";
import { resolveGemBackground, resolveGemIcon } from "./resolvers/gem-art";
import { GemTooltipCard } from "./gem-tooltip/GemTooltipCard";
import type { GemTooltipTarget } from "./gem-tooltip/gem-tooltip-loader";
import { SpriteIcon } from "./SpriteIcon";
import { useAssetManifest } from "./resolvers/asset-context-state";
import { useGemTooltip } from "./gem-tooltip/gem-tooltip-loader";

const GEM_PREVIEW_WIDTH = 212;
const GEM_PREVIEW_HEIGHT = 112;
const GEM_PREVIEW_ICON_SIZE = 32;

/**
 * The `PoE` 2 `gem_backgrounds` artwork banner of a gem with its icon, or nothing without art. The
 * gem name is the first line of the tooltip below it, as upstream.
 */
interface GemArtBannerProps {
  readonly nameSpec: string;
  readonly skillId: string | null | undefined;
}

function GemArtBanner({ nameSpec, skillId }: GemArtBannerProps): JSX.Element | undefined {
  const { game, manifest } = useAssetManifest();
  const bgRect = resolveGemBackground(manifest, nameSpec, skillId ?? undefined);
  if (bgRect === undefined) {
    return undefined;
  }
  const iconRect = resolveGemIcon(manifest, nameSpec, skillId ?? undefined);
  return (
    <div className="gem-hover-art" aria-hidden="true">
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
      </div>
    </div>
  );
}

interface GemHoverPreviewProps extends GemTooltipTarget {
  /** Lines below the gem tooltip, such as the stat changes of choosing the gem. */
  readonly children?: ReactNode | undefined;
}

/**
 * The hover card of a hovered or focused gem in `PoE` 1 and `PoE` 2: the `PoE` 2 artwork banner
 * when available, and the gem tooltip of the active game.
 */
function GemHoverPreview({ children, ...target }: GemHoverPreviewProps): JSX.Element {
  const { game } = useAssetManifest();
  const state = useGemTooltip(game, target);
  return (
    <div className="gem-hover-preview" role="tooltip">
      <GemArtBanner nameSpec={target.nameSpec} skillId={target.skillId} />
      <GemTooltipCard nameSpec={target.nameSpec} state={state} />
      {children}
    </div>
  );
}

export { GemHoverPreview };
