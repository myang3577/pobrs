// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { BaselineComparison } from "../../state/use-baseline-comparison";
import type { BuildView } from "../../backend/types";
import type { JSX } from "react";
import { SavedBaselinePicker } from "./SavedBaselinePicker";
import type { SavedBuilds } from "../../state/saved-builds/use-saved-builds";
import { ViewDiffButton } from "./ViewDiffButton";

interface BaselineControlsProps {
  readonly build: BuildView;
  readonly comparison: BaselineComparison;
  readonly savedBuilds: SavedBuilds;
}

/** Pin Baseline button when idle, or the status chip with Re-pin and Clear when active. */
function renderBaselineControl(
  build: BuildView,
  comparison: BaselineComparison,
  savedBuilds: SavedBuilds,
): JSX.Element {
  const { baseline, pin, clear } = comparison;
  if (baseline === undefined) {
    return (
      <button
        type="button"
        title="Pin the calculated stats to compare later edits against them"
        onClick={() => {
          pin(build);
        }}
      >
        Pin Baseline
      </button>
    );
  }
  return (
    <span className="badge baseline-chip" role="group" aria-label="Baseline comparison">
      <span>Comparing vs {baseline.label}</span>
      {baseline.savedName !== undefined && (
        <ViewDiffButton name={baseline.savedName} build={build} compare={savedBuilds.compare} />
      )}
      <button
        type="button"
        title="Pin the current stats as the new baseline"
        onClick={() => {
          pin(build);
        }}
      >
        Re-pin
      </button>
      <button type="button" onClick={clear}>
        Clear
      </button>
    </span>
  );
}

/** Pin Baseline button or active baseline chip, alongside the saved-build comparison picker. */
function BaselineControls({ build, comparison, savedBuilds }: BaselineControlsProps): JSX.Element {
  return (
    <>
      {renderBaselineControl(build, comparison, savedBuilds)}
      <SavedBaselinePicker game={build.game} savedBuilds={savedBuilds} comparison={comparison} />
    </>
  );
}

export { BaselineControls };
