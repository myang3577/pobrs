import type { JSX, ReactNode } from "react";
import type { SkillEditPreview } from "../../../backend/types";
import { StatDiffSection } from "../../../shared/StatDiffSection";
import { useShowDiffs } from "../../../shared/diff-visibility/diff-visibility";
import { useSkillEditPreview } from "./skill-edit-preview";

const NONE = 0;
const FIRST_GEM = 0;

interface StatCompareTooltipProps {
  readonly kind: SkillEditPreview["kind"];
  readonly groupIndex: number;
  readonly gemIndex?: number | undefined;
  /** The heading of the stat changes, without the colon. */
  readonly heading: string;
  /** Lines above the stat changes. */
  readonly children?: ReactNode | undefined;
}

/**
 * A tooltip with the stat changes of a skill edit, as upstream `AddStatComparesToTooltip`. Without
 * other lines, it shows only when the edit changes a stat.
 */
function StatCompareTooltip({
  kind,
  groupIndex,
  gemIndex = FIRST_GEM,
  heading,
  children,
}: StatCompareTooltipProps): JSX.Element | undefined {
  const deltas = useSkillEditPreview(kind, [groupIndex, gemIndex]);
  const showDiffs = useShowDiffs();
  const changes = deltas?.length ?? NONE;
  if (children === undefined && (!showDiffs || changes === NONE)) {
    return undefined;
  }
  return (
    <div className="skill-group-tooltip" role="tooltip">
      {children}
      {deltas !== undefined && (
        <StatDiffSection heading={heading} deltas={deltas} className="tree-diff" />
      )}
    </div>
  );
}

export { StatCompareTooltip };
