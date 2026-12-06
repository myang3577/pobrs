import { resolveUiIconUrl, useAssetManifest } from "./resolvers/asset-context-state";
import type { JSX } from "react";

interface RaritySeparatorProps {
  readonly iconKey: string | undefined;
}

/** Renders a PoE rarity separator bar when present in `manifest.ui_icons`. */
function RaritySeparator({ iconKey }: RaritySeparatorProps): JSX.Element | undefined {
  const { game, manifest } = useAssetManifest();
  if (iconKey === undefined) {
    return undefined;
  }
  const url = resolveUiIconUrl(game, manifest, iconKey);
  if (url === undefined) {
    return undefined;
  }
  return <img className="item-card-sep" src={url} alt="" aria-hidden="true" />;
}

export { RaritySeparator };
