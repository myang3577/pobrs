import type { JSX } from "react";
import { resolvePortraitUrl } from "./resolvers/portrait-art";
import { useAssetManifest } from "./resolvers/asset-context-state";

interface ClassPortraitProps {
  readonly ascendClassName: string | null | undefined;
  readonly className: string | null | undefined;
}

/** Framed circular class/ascendancy portrait badge for the build header. */
function ClassPortrait({
  ascendClassName,
  className,
}: ClassPortraitProps): JSX.Element | undefined {
  const { game, manifest } = useAssetManifest();
  const url = resolvePortraitUrl(game, manifest, { ascendClassName, className });
  if (url === undefined) {
    return undefined;
  }
  return (
    <span className="header-portrait-frame" aria-hidden="true">
      <img className="header-portrait-img" src={url} alt="" />
    </span>
  );
}

export { ClassPortrait };
