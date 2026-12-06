import type { JSX } from "react";
import type { SlotItemHint } from "./resolvers/slot-art";
import { resolveSlotIconUrl } from "./resolvers/slot-art";
import { useAssetManifest } from "./resolvers/asset-context-state";

interface SlotIconProps {
  readonly slot: string;
  readonly item?: SlotItemHint | undefined;
  readonly className?: string | undefined;
}

function slotImageClass(className: string | undefined): string {
  if (className === undefined) {
    return "slot-silhouette-icon";
  }
  return `slot-silhouette-icon ${className}`;
}

/** Renders a subtle equipment slot silhouette icon (`aria-hidden="true"`), or nothing if absent. */
function SlotIcon({ slot, item, className }: SlotIconProps): JSX.Element | undefined {
  const { game, manifest } = useAssetManifest();
  const url = resolveSlotIconUrl(game, manifest, { item, slot });
  if (url === undefined) {
    return undefined;
  }
  return <img className={slotImageClass(className)} src={url} alt="" aria-hidden="true" />;
}

export { SlotIcon };
