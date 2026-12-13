import type { PreviewGemGroup, PreviewGemRow } from "./preview-gems";
import { GemIcon } from "../../../assets/ui-art/GemIcon";
import type { JSX } from "react";

function flagAttr(flag: boolean): "true" | undefined {
  if (flag) {
    return "true";
  }
  return undefined;
}

function groupClassName(group: PreviewGemGroup): string {
  const classes = ["preview-gem-group"];
  if (group.isMain) {
    classes.push("preview-gem-group-main");
  }
  if (!group.enabled) {
    classes.push("preview-gem-group-disabled");
  }
  return classes.join(" ");
}

function gemRowClassName(gem: PreviewGemRow): string {
  const classes = ["preview-gem-row"];
  if (gem.isSupport) {
    classes.push("preview-gem-support");
  } else {
    classes.push("preview-gem-active");
  }
  if (!gem.enabled) {
    classes.push("preview-gem-disabled");
  }
  return classes.join(" ");
}

function gemKind(isSupport: boolean): "active" | "support" {
  if (isSupport) {
    return "support";
  }
  return "active";
}

interface PreviewGemGroupCardProps {
  readonly group: PreviewGemGroup;
}

/** One read-only socket group card with main/disabled states, source label, and ordered gems. */
function PreviewGemGroupCard({ group }: PreviewGemGroupCardProps): JSX.Element {
  return (
    <article
      className={groupClassName(group)}
      data-main={flagAttr(group.isMain)}
      data-disabled={flagAttr(!group.enabled)}
      aria-label={group.title}
    >
      <div className="preview-gem-group-header">
        <h3 className="preview-gem-group-title">{group.title}</h3>
        <div className="preview-gem-group-badges">
          {group.isMain && (
            <span className="badge skill-main-badge" title="Main skill group of the build">
              Main
            </span>
          )}
          {group.slotBadge !== undefined && (
            <span className="badge preview-gem-slot">{group.slotBadge}</span>
          )}
          {!group.enabled && <span className="badge warn">Disabled</span>}
        </div>
      </div>
      {group.source !== undefined && (
        <p className="preview-gem-source muted">Source: {group.source}</p>
      )}
      <ul className="preview-gem-list">
        {group.gems.map((gem) => (
          <li
            key={gem.key}
            className={gemRowClassName(gem)}
            data-kind={gemKind(gem.isSupport)}
            data-disabled={flagAttr(!gem.enabled)}
          >
            <span className="preview-gem-identity">
              <GemIcon nameSpec={gem.name} skillId={gem.skillId} />
              <span className={`preview-gem-name ${gem.colorClass}`}>{gem.name}</span>
            </span>
            {gem.levelQuality !== undefined && (
              <span className="preview-gem-meta">{gem.levelQuality}</span>
            )}
          </li>
        ))}
      </ul>
      {group.imbuedSupport !== undefined && (
        <p className="preview-gem-imbued muted">Imbued: {group.imbuedSupport}</p>
      )}
    </article>
  );
}

export { PreviewGemGroupCard };
