// Null clears the count; integer bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Inline handlers and DOM events are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { useState } from "react";

interface IntegerStepInputProps {
  readonly ariaLabel: string;
  readonly value: string;
  readonly min?: number | undefined;
  readonly max?: number | undefined;
  readonly onCommit: (value: number | null) => Promise<boolean>;
}

const DEFAULT_MIN = 0;
const DEFAULT_MAX = 999;

function clamp(value: number, min: number, max: number): number {
  return Math.min(Math.max(value, min), max);
}

function parseNonNegative(text: string): number {
  const trimmed = text.trim();
  if (/^\d+$/u.test(trimmed)) {
    return Number(trimmed);
  }
  return 0;
}

function parseCommitted(
  text: string,
  min: number,
  max: number,
): { readonly nextText: string; readonly nextValue: number | null } | undefined {
  const trimmed = text.trim();
  if (trimmed === "") {
    return { nextText: "", nextValue: null };
  }
  if (!/^\d+$/u.test(trimmed)) {
    return undefined;
  }
  const parsed = clamp(Number(trimmed), min, max);
  return { nextText: String(parsed), nextValue: parsed };
}

/**
 * Upstream 52×16 integer edit with separate `+` and `-` buttons on the right
 * (`EditControl.lua:68-76`). Commits typed values on blur or Enter, and steps immediately on
 * `+` / `-` button clicks or ArrowUp / ArrowDown keys.
 */
function IntegerStepInput({
  ariaLabel,
  value,
  min = DEFAULT_MIN,
  max = DEFAULT_MAX,
  onCommit,
}: IntegerStepInputProps): JSX.Element {
  const [draft, setDraft] = useState(value);
  const [source, setSource] = useState(value);
  if (source !== value) {
    setSource(value);
    setDraft(value);
  }

  function commitText(text: string): void {
    const result = parseCommitted(text, min, max);
    if (result === undefined) {
      setDraft(value);
      return;
    }
    setDraft(result.nextText);
    if (result.nextText !== value) {
      void onCommit(result.nextValue);
    }
  }

  function step(delta: number): void {
    const next = clamp(parseNonNegative(draft) + delta, min, max);
    setDraft(String(next));
    void onCommit(next);
  }

  function handleKeyDown(event: React.KeyboardEvent<HTMLInputElement>): void {
    if (event.key === "Enter") {
      commitText(draft);
    } else if (event.key === "ArrowUp") {
      event.preventDefault();
      step(1);
    } else if (event.key === "ArrowDown") {
      event.preventDefault();
      step(-1);
    }
  }

  return (
    <span className="calcs-int-edit">
      <input
        type="text"
        inputMode="numeric"
        aria-label={ariaLabel}
        className="calcs-int-input"
        value={draft}
        onChange={(event) => {
          setDraft(event.target.value.replaceAll(/\D/gu, ""));
        }}
        onBlur={() => {
          commitText(draft);
        }}
        onKeyDown={handleKeyDown}
      />
      <button
        type="button"
        className="calcs-int-step"
        aria-label={`Increase ${ariaLabel}`}
        onClick={() => {
          step(1);
        }}
      >
        +
      </button>
      <button
        type="button"
        className="calcs-int-step"
        aria-label={`Decrease ${ariaLabel}`}
        onClick={() => {
          step(-1);
        }}
      >
        -
      </button>
    </span>
  );
}

export { IntegerStepInput };
