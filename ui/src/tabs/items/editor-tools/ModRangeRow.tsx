// Inline handlers are idiomatic React; percentages and slider bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly mod records.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemRollableMod } from "../../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

const PERCENT_SCALE = 100;

interface ModRangeRowProps {
  readonly itemId: number;
  readonly mod: ItemRollableMod;
  readonly disabled: boolean;
  readonly onCommit: (itemId: number, lineId: number, value: number) => Promise<boolean>;
}

function toPercent(range: number): number {
  return Math.round(Math.min(1, Math.max(0, range)) * PERCENT_SCALE);
}

/** Single modifier roll slider that commits on release or blur, never per pointer movement. */
function ModRangeRow({ itemId, mod, disabled, onCommit }: ModRangeRowProps): JSX.Element {
  const committedPercent = toPercent(mod.range);
  const [draftPercent, setDraftPercent] = useState(committedPercent);
  const [trackedRange, setTrackedRange] = useState(mod.range);

  if (trackedRange !== mod.range) {
    setTrackedRange(mod.range);
    setDraftPercent(committedPercent);
  }

  function commit(): void {
    if (disabled || draftPercent === committedPercent) {
      return;
    }
    void onCommit(itemId, mod.line_id, draftPercent / PERCENT_SCALE);
  }

  return (
    <label className="mod-range-row">
      <span className="mod-range-text">{mod.text}</span>
      <span className="mod-range-control">
        <input
          type="range"
          min={0}
          max={100}
          step={1}
          aria-label={`Roll for ${mod.text}`}
          value={draftPercent}
          disabled={disabled}
          onChange={(event) => {
            setDraftPercent(Number(event.target.value));
          }}
          onPointerUp={commit}
          onKeyUp={commit}
          onBlur={commit}
        />
        <span className="mod-range-percent">{draftPercent}%</span>
      </span>
    </label>
  );
}

export { ModRangeRow };
