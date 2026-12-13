import { ClassPortrait } from "../../assets/ui-art/ClassPortrait";
import type { JSX } from "react";
import type { PreviewHeaderData } from "./preview-types";

interface PreviewHeaderProps {
  readonly header: PreviewHeaderData;
}

/** Build preview title row with optional class portrait, game badge, and tree version. */
function PreviewHeader({ header }: PreviewHeaderProps): JSX.Element {
  return (
    <div className="preview-header">
      <ClassPortrait ascendClassName={header.ascendClassName} className={header.className} />
      <div className="preview-title-block">
        <h1 className="preview-title">{header.title}</h1>
        <div className="preview-meta">
          <span className="badge">{header.gameLabel}</span>
          {header.treeVersion !== undefined && (
            <span className="badge" title="Passive tree version">
              {header.treeVersion}
            </span>
          )}
        </div>
      </div>
    </div>
  );
}

export { PreviewHeader };
