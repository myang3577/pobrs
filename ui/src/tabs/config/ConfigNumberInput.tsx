// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useRef, useState } from "react";
import type { JSX } from "react";

interface ConfigNumberInputProps {
  readonly name: string;
  readonly value: string;
  readonly className?: string;
  readonly min?: number;
  readonly max?: number;
  readonly integer?: boolean;
  readonly onCommit: (value: number) => Promise<boolean>;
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
  onCommit,
}: ConfigNumberInputProps): JSX.Element {
  const [draft, setDraft] = useState(value);
  const pendingRef = useRef<number | undefined>(undefined);

  async function sendCommit(next: number): Promise<void> {
    pendingRef.current = next;
    const ok = await onCommit(next);
    if (pendingRef.current === next) {
      pendingRef.current = undefined;
    }
    if (!ok) {
      setDraft(value);
    }
  }

  async function commit(): Promise<void> {
    const next = parseDraftNumber(draft, { integer, max, min });
    if (next === undefined) {
      setDraft(value);
      return;
    }
    const nextStr = String(next);
    setDraft(nextStr);
    if (nextStr === value || pendingRef.current === next) {
      return;
    }
    await sendCommit(next);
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
