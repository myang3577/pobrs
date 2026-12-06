// Inline handlers are idiomatic React; quality bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX, KeyboardEvent } from "react";
import { useState } from "react";

interface QualityInputProps {
  readonly label: string;
  readonly ariaLabel: string;
  readonly value: number | null;
  readonly fallback: number;
  readonly max: number;
  readonly disabled: boolean;
  readonly onCommit: (value: number) => Promise<boolean>;
}

function clampQuality(raw: string, max: number): number | undefined {
  const parsed = Math.trunc(Number(raw));
  if (raw.trim() === "" || !Number.isFinite(parsed)) {
    return undefined;
  }
  return Math.min(max, Math.max(0, parsed));
}

/** Numeric quality field that commits clamped integer values on blur or Enter. */
function QualityInput({
  label,
  ariaLabel,
  value,
  fallback,
  max,
  disabled,
  onCommit,
}: QualityInputProps): JSX.Element {
  const [draft, setDraft] = useState(String(value ?? fallback));
  const [tracked, setTracked] = useState(value);
  if (tracked !== value) {
    setTracked(value);
    setDraft(String(value ?? fallback));
  }

  async function commit(): Promise<void> {
    const parsed = clampQuality(draft, max);
    if (parsed !== undefined && parsed !== value) {
      const ok = await onCommit(parsed);
      if (!ok) {
        setDraft(String(value ?? fallback));
      }
      return;
    }
    setDraft(String(value ?? fallback));
  }

  function handleEnter(event: KeyboardEvent<HTMLInputElement>): void {
    if (event.key === "Enter") {
      event.preventDefault();
      void commit();
    }
  }

  return (
    <label className="item-control-row">
      <span>{label}</span>
      <input
        type="number"
        aria-label={ariaLabel}
        min={0}
        max={max}
        value={draft}
        disabled={disabled}
        onChange={(event) => {
          setDraft(event.target.value);
        }}
        onBlur={() => {
          void commit();
        }}
        onKeyDown={handleEnter}
      />
    </label>
  );
}

export { QualityInput };
