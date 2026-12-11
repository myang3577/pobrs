// Inline handlers are idiomatic React; slot numbers read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

import type { JSX } from "react";

interface AnointSlotsProps {
  readonly anoints: readonly string[];
  readonly slotCount: number;
  /** The zero-based anoint that the picker sets. */
  readonly slot: number;
  readonly disabled: boolean;
  readonly onChoose: (slot: number) => void;
  readonly onClear: (slot: number) => void;
}

/** The name of an anoint. An item with one anoint needs no number. */
function anointName(slot: number, slotCount: number): string {
  if (slotCount === 1) {
    return "Anoint";
  }
  return `Anoint ${slot + 1}`;
}

/** The anoints of an item, and the next one that it can get. */
function AnointSlots({
  anoints,
  slotCount,
  slot,
  disabled,
  onChoose,
  onClear,
}: AnointSlotsProps): JSX.Element {
  const shown = Math.max(anoints.length, Math.min(anoints.length + 1, slotCount));
  return (
    <>
      {Array.from({ length: shown }, (_value, index) => {
        const name = anointName(index, slotCount);
        return (
          <div key={name} className="craft-row">
            <span className="craft-label">{name}</span>
            <span className="craft-current">{anoints[index] ?? "None"}</span>
            {slotCount > 1 && (
              <button
                type="button"
                aria-label={`Set ${name.toLowerCase()}`}
                aria-pressed={index === slot}
                disabled={disabled}
                onClick={() => {
                  onChoose(index);
                }}
              >
                Set
              </button>
            )}
            {index < anoints.length && (
              <button
                type="button"
                disabled={disabled}
                aria-label={`Clear ${name.toLowerCase()}`}
                onClick={() => {
                  onClear(index);
                }}
              >
                Clear
              </button>
            )}
          </div>
        );
      })}
    </>
  );
}

export { AnointSlots };
