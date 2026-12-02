// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { useState } from "react";

interface ConfigNumberInputProps {
  readonly name: string;
  readonly value: string;
  readonly className?: string;
  readonly min?: number;
  readonly max?: number;
  readonly onCommit: (value: number) => Promise<void>;
}

function clampBound(value: number, min: number | undefined, max: number | undefined): number {
  let result = value;
  if (min !== undefined) {
    result = Math.max(min, result);
  }
  if (max !== undefined) {
    result = Math.min(max, result);
  }
  return result;
}

/**
 * Number field that sends the committed value on blur or Enter, not on each key press.
 * The parent sets a new `key` when the saved value changes, which resets the draft.
 */
function ConfigNumberInput({
  name,
  value,
  className,
  min,
  max,
  onCommit,
}: ConfigNumberInputProps): JSX.Element {
  const [draft, setDraft] = useState(value);
  function commit(): void {
    const parsed = Number(draft);
    if (draft.trim() !== "" && Number.isFinite(parsed)) {
      const next = clampBound(parsed, min, max);
      setDraft(String(next));
      if (String(next) !== value) {
        void onCommit(next);
      }
    }
  }
  return (
    <input
      type="number"
      aria-label={name}
      className={className}
      min={min}
      max={max}
      value={draft}
      onChange={(event) => {
        setDraft(event.target.value);
      }}
      onBlur={commit}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          commit();
        }
      }}
    />
  );
}

export { ConfigNumberInput };
