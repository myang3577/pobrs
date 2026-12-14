// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, RefObject } from "react";
import { useRef, useState } from "react";

interface ConfigNumberInputProps {
  readonly name: string;
  readonly value: string;
  readonly className?: string | undefined;
  readonly min?: number | undefined;
  readonly max?: number | undefined;
  readonly integer?: boolean | undefined;
  readonly placeholder?: string | undefined;
  readonly title?: string | undefined;
  readonly onCommit: (value: number) => Promise<boolean>;
  /** When set, committing a blank field calls `onClear` instead of reverting to `value`. */
  readonly onClear?: (() => Promise<boolean>) | undefined;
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

const INTEGER_STEP = 1;

/** The step of the field. A decimal field takes any decimal, as upstream does. */
function stepOf(integer: boolean): number | "any" {
  if (integer) {
    return INTEGER_STEP;
  }
  return "any";
}

interface DraftBounds {
  readonly integer: boolean;
  readonly max: number | undefined;
  readonly min: number | undefined;
}

function parseDraftNumber(draft: string, { integer, max, min }: DraftBounds): number | undefined {
  const parsed = Number(draft);
  if (draft.trim() === "" || !Number.isFinite(parsed)) {
    return undefined;
  }
  let normalized = parsed;
  if (integer) {
    normalized = Math.round(parsed);
  }
  return clampBound(normalized, min, max);
}

type PendingKey = number | "clear";

interface PendingAction {
  readonly key: PendingKey;
  readonly action: () => Promise<boolean>;
  readonly revert: () => void;
}

async function runPendingAction(
  pendingRef: RefObject<PendingKey | undefined>,
  { action, key, revert }: PendingAction,
): Promise<void> {
  pendingRef.current = key;
  const ok = await action();
  if (pendingRef.current === key) {
    pendingRef.current = undefined;
  }
  if (!ok) {
    revert();
  }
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
  integer = false,
  placeholder,
  title,
  onCommit,
  onClear,
}: ConfigNumberInputProps): JSX.Element {
  const [draft, setDraft] = useState(value);
  const pendingRef = useRef<PendingKey | undefined>(undefined);

  function revert(): void {
    setDraft(value);
  }

  async function commitNumber(): Promise<void> {
    const next = parseDraftNumber(draft, { integer, max, min });
    if (next === undefined) {
      revert();
      return;
    }
    const nextStr = String(next);
    setDraft(nextStr);
    if (nextStr === value || pendingRef.current === next) {
      return;
    }
    await runPendingAction(pendingRef, {
      action: async () => onCommit(next),
      key: next,
      revert,
    });
  }

  async function commit(): Promise<void> {
    if (draft.trim() === "" && onClear !== undefined) {
      setDraft("");
      if (value !== "" && pendingRef.current !== "clear") {
        await runPendingAction(pendingRef, { action: onClear, key: "clear", revert });
      }
      return;
    }
    await commitNumber();
  }

  return (
    <input
      type="number"
      aria-label={name}
      className={className}
      min={min}
      step={stepOf(integer)}
      max={max}
      placeholder={placeholder}
      title={title}
      value={draft}
      onChange={(event) => {
        setDraft(event.target.value);
      }}
      onBlur={() => {
        void commit();
      }}
      onKeyDown={(event) => {
        if (event.key === "Enter") {
          void commit();
        }
      }}
    />
  );
}

export { ConfigNumberInput };
