// Inline handlers are idiomatic React; percentages and slider bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly mod records.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useEffect, useRef, useState } from "react";
import type { ItemRollableMod } from "../../../backend/types";
import type { JSX } from "react";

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

/** A roll sent to the server, and the server range it was sent from. */
interface SubmittedRoll {
  readonly range: number;
  readonly percent: number;
}

/** The percentage that the server range moves to: a pending roll, else the committed roll. */
function targetPercent(
  last: SubmittedRoll | undefined,
  range: number,
  committedPercent: number,
): number {
  if (last?.range === range) {
    return last.percent;
  }
  return committedPercent;
}

/**
 * Sends rolls and keeps the last roll sent. Release, key up, and blur all commit, and the server
 * range changes only after the refresh, so the last roll stops a second call for the same value.
 */
function useRollSubmission({
  itemId,
  mod,
  onCommit,
}: Pick<ModRangeRowProps, "itemId" | "mod" | "onCommit">): {
  readonly submittedRef: { readonly current: SubmittedRoll | undefined };
  readonly submit: (submitted: SubmittedRoll) => Promise<void>;
} {
  const submittedRef = useRef<SubmittedRoll | undefined>(undefined);

  // A new server range, such as after Undo, makes the last roll stale.
  useEffect(() => {
    submittedRef.current = undefined;
  }, [itemId, mod.line_id, mod.range]);

  async function submit(submitted: SubmittedRoll): Promise<void> {
    submittedRef.current = submitted;
    let applied = false;
    try {
      applied = await onCommit(itemId, mod.line_id, submitted.percent / PERCENT_SCALE);
    } catch {
      // The edit handler reports its errors. A rejected edit is a failed edit.
      applied = false;
    }
    // A failed edit leaves the range as it was. The same value may be sent again.
    if (!applied && submittedRef.current === submitted) {
      submittedRef.current = undefined;
    }
  }

  return { submit, submittedRef };
}

/** Single modifier roll slider that commits on release or blur, never per pointer movement. */
function ModRangeRow({ itemId, mod, disabled, onCommit }: ModRangeRowProps): JSX.Element {
  const committedPercent = toPercent(mod.range);
  const [draftPercent, setDraftPercent] = useState(committedPercent);
  const [trackedRange, setTrackedRange] = useState(mod.range);
  const { submit, submittedRef } = useRollSubmission({ itemId, mod, onCommit });

  if (trackedRange !== mod.range) {
    setTrackedRange(mod.range);
    setDraftPercent(committedPercent);
  }

  function commit(): void {
    const target = targetPercent(submittedRef.current, mod.range, committedPercent);
    if (disabled || draftPercent === target) {
      return;
    }
    void submit({ percent: draftPercent, range: mod.range });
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
