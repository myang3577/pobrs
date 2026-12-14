// Null clears the count; integer bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// Inline handlers and DOM events are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useRef, useState } from "react";
import type { JSX } from "react";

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

async function runCommit(
  onCommit: (value: number | null) => Promise<boolean>,
  nextValue: number | null,
  onDone: () => void,
): Promise<void> {
  try {
    await onCommit(nextValue);
  } finally {
    onDone();
  }
}

function useIntegerDraft(
  value: string,
  onCommit: (value: number | null) => Promise<boolean>,
): {
  readonly shown: string;
  readonly setDigits: (raw: string) => void;
  readonly resetDraft: () => void;
  readonly submit: (nextValue: number | null, optimisticText: string) => void;
} {
  const [draft, setDraft] = useState<string>();
  const [source, setSource] = useState(value);
  const seqRef = useRef(0);
  if (source !== value) {
    setSource(value);
    setDraft(undefined);
  }
  function submit(nextValue: number | null, optimisticText: string): void {
    seqRef.current += 1;
    const seq = seqRef.current;
    setDraft(optimisticText);
    void runCommit(onCommit, nextValue, () => {
      if (seqRef.current === seq) {
        setDraft(undefined);
      }
    });
  }
  function setDigits(raw: string): void {
    seqRef.current += 1;
    setDraft(raw.replaceAll(/\D/gu, ""));
  }
  return {
    resetDraft: () => {
      setDraft(undefined);
    },
    setDigits,
    shown: draft ?? value,
    submit,
  };
}

/**
 * Upstream 52×16 integer edit with separate `+` and `-` buttons on the right
 * (`EditControl.lua:68-76`). Commits typed values on blur or Enter, steps immediately on
 * `+` / `-` button clicks or ArrowUp / ArrowDown keys, and resyncs to the stored `value`
 * after each commit completes (`Build.lua:2129-2141`).
 */
function IntegerStepInput({
  ariaLabel,
  value,
  min = DEFAULT_MIN,
  max = DEFAULT_MAX,
  onCommit,
}: IntegerStepInputProps): JSX.Element {
  const { resetDraft, setDigits, shown, submit } = useIntegerDraft(value, onCommit);

  function commitText(text: string): void {
    const result = parseCommitted(text, min, max);
    if (result === undefined || result.nextText === value) {
      resetDraft();
      return;
    }
    submit(result.nextValue, result.nextText);
  }

  function step(delta: number): void {
    const next = clamp(parseNonNegative(shown) + delta, min, max);
    submit(next, String(next));
  }

  function handleKeyDown(event: React.KeyboardEvent<HTMLInputElement>): void {
    if (event.key === "Enter") {
      commitText(shown);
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
        value={shown}
        onChange={(event) => {
          setDigits(event.target.value);
        }}
        onBlur={() => {
          commitText(shown);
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
