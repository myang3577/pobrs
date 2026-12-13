import type { BuildView } from "../../../backend/types";
import type { JSX } from "react";
import { PreviewGear } from "./PreviewGear";
import { PreviewGems } from "./PreviewGems";
import { buildPreviewGear } from "./preview-gear";
import { buildPreviewGemGroups } from "./preview-gems";

interface PreviewLoadoutProps {
  readonly build: BuildView;
}

/** Side-by-side Gear and Gems sections of the Preview tab. */
function PreviewLoadout({ build }: PreviewLoadoutProps): JSX.Element {
  const items = buildPreviewGear(build);
  const groups = buildPreviewGemGroups(build);
  return (
    <div className="preview-loadout">
      <PreviewGear items={items} />
      <PreviewGems groups={groups} />
    </div>
  );
}

export { PreviewLoadout };
