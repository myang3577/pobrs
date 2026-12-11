import type { JSX } from "react";
import type { SlotItemHint } from "./resolvers/slot-art";
import { resolveSlotIconUrl } from "./resolvers/slot-art";
import { useAssetManifest } from "./resolvers/asset-context-state";

interface SlotIconProps {
  readonly slot: string;
  readonly item?: SlotItemHint | undefined;
}

/** Renders a subtle equipment slot silhouette icon (`aria-hidden="true"`), or nothing if absent. */
function SlotIcon({ slot, item }: SlotIconProps): JSX.Element | undefined {
  const assets = useAssetManifest();
  const url = resolveSlotIconUrl(assets, { item, slot });
  if (url === undefined) {
    return undefined;
  }
  return <img className="slot-silhouette-icon" src={url} alt="" aria-hidden="true" />;
}

export { SlotIcon };
