import type { JSX } from "react";
import type { PreviewStatGroup } from "./preview-types";
import { PreviewStatGroupRow } from "./PreviewStatGroupRow";

interface PreviewStatsProps {
  readonly evaluated: boolean;
  readonly groups: readonly PreviewStatGroup[];
}

const NONE = 0;

/** Summary stat rows grouped into Core, Defence, Offence, and Choices. */
function PreviewStats({ evaluated, groups }: PreviewStatsProps): JSX.Element {
  return (
    <div className="preview-stats">
      {!evaluated && <p className="muted">Load game data to calculate build stats.</p>}
      {groups.length > NONE &&
        groups.map((group) => <PreviewStatGroupRow key={group.id} group={group} />)}
    </div>
  );
}

export { PreviewStats };
