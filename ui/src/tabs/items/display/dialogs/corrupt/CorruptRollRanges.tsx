// Inline handlers are idiomatic React; slider range bounds 78..122 read clearest as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Readonly roll range lines are safe to render.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CorruptRollRangeLine } from "../../../../../backend/types";
import type { JSX } from "react";

const MIN_STEP = 78;
const MAX_STEP = 122;

interface CorruptRollRangesProps {
  readonly lines: readonly CorruptRollRangeLine[];
  readonly values: Readonly<Record<number, number>>;
  readonly onChange: (explicitIndex: number, value: number) => void;
}

function stepIndexFor(value: number): number {
  const step = Math.round(value * 100);
  return Math.min(MAX_STEP, Math.max(MIN_STEP, step)) - MIN_STEP;
}

/**
 * Roll Ranges panel of upstream "Corrupt Item" / "Corrupted Item" (`ItemsTab.lua:3518-3552`):
 * one 0.78-1.22 multiplier slider per scalable explicit modifier line.
 */
function CorruptRollRanges({ lines, values, onChange }: CorruptRollRangesProps): JSX.Element {
  if (lines.length === 0) {
    return <p className="muted">No scalable explicit modifiers.</p>;
  }
  return (
    <div className="craft-subsection" role="group" aria-label="Corrupted roll ranges">
      {lines.map((entry) => {
        const current = values[entry.explicit_index] ?? entry.current;
        const stepInt = Math.round(current * 100);
        const label = entry.labels[stepIndexFor(current)] ?? entry.labels[0] ?? "";
        return (
          <div key={entry.explicit_index} className="craft-row">
            <span className="craft-label">{current.toFixed(2)}</span>
            <input
              type="range"
              aria-label={`Roll range for ${label}`}
              min={MIN_STEP}
              max={MAX_STEP}
              step={1}
              value={stepInt}
              onChange={(event) => {
                onChange(entry.explicit_index, Number(event.target.value) / 100);
              }}
            />
            <span className="craft-mod-text">{label}</span>
          </div>
        );
      })}
    </div>
  );
}

export { CorruptRollRanges };
