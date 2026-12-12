import type { JSX } from "react";
import type { StatDelta } from "../backend/types";
import { StatDeltaList } from "../stats/StatDeltaList";
import { useShowDiffs } from "./diff-visibility/diff-visibility";

const NONE = 0;

interface StatDiffSectionProps {
  readonly heading: string;
  readonly deltas: readonly StatDelta[];
  readonly className: string;
}

/** A headed stat-diff block of a hover preview. Hidden without deltas or while diffs are hidden. */
function StatDiffSection({
  heading,
  deltas,
  className,
}: StatDiffSectionProps): JSX.Element | undefined {
  const showDiffs = useShowDiffs();
  if (!showDiffs || deltas.length === NONE) {
    return undefined;
  }
  return (
    <div className={className}>
      <div className="muted">{heading}:</div>
      <StatDeltaList deltas={deltas} />
    </div>
  );
}

export { StatDiffSection };
