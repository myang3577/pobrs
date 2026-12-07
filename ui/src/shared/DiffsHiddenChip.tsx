import type { JSX } from "react";
import { useDiffVisibility } from "./diff-visibility";

/** A status chip while Ctrl+D hides stat diffs. A click shows them again. */
function DiffsHiddenChip(): JSX.Element | undefined {
  const { showDiffs, toggleShowDiffs } = useDiffVisibility();
  if (showDiffs) {
    return undefined;
  }
  return (
    <button
      type="button"
      className="diffs-hidden-chip"
      title="Show stat diffs again"
      onClick={toggleShowDiffs}
    >
      Diffs hidden (Ctrl+D)
    </button>
  );
}

export { DiffsHiddenChip };
