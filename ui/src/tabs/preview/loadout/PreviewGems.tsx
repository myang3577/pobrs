import type { JSX } from "react";
import type { PreviewGemGroup } from "./preview-gems";
import { PreviewGemGroupCard } from "./PreviewGemGroupCard";

const EMPTY = 0;

interface PreviewGemsProps {
  readonly groups: readonly PreviewGemGroup[];
}

/** Read-only socket groups of the active skill set in build order. */
function PreviewGems({ groups }: PreviewGemsProps): JSX.Element {
  if (groups.length === EMPTY) {
    return (
      <section aria-label="Gems" className="preview-section preview-gems">
        <h2 className="preview-section-title">Gems</h2>
        <p className="muted">No skill groups.</p>
      </section>
    );
  }

  return (
    <section aria-label="Gems" className="preview-section preview-gems">
      <h2 className="preview-section-title">Gems</h2>
      <div className="preview-gem-groups">
        {groups.map((group) => (
          <PreviewGemGroupCard key={group.index} group={group} />
        ))}
      </div>
    </section>
  );
}

export { PreviewGems };
