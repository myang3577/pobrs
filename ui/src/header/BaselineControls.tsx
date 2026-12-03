// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BaselineComparison } from "../state/use-baseline-comparison";
import type { BuildView } from "../backend/types";
import type { JSX } from "react";

interface BaselineControlsProps {
  readonly build: BuildView;
  readonly comparison: BaselineComparison;
}

/** The Pin Baseline button, or the status chip of the pinned baseline with Re-pin and Clear. */
function BaselineControls({ build, comparison }: BaselineControlsProps): JSX.Element {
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

export { BaselineControls };
