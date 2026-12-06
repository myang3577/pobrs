// Inline handlers are idiomatic React; socket indices and null payloads mirror IPC.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable unicorn/no-null */

// Props and catalog maps use ReadonlyMap/array shapes.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { RuneOption } from "../../../backend/types";

interface RuneSocketControlsProps {
  readonly itemId: number;
  readonly runes: readonly (string | null)[];
  readonly compatibleRunes: readonly string[];
  readonly catalog: readonly RuneOption[];
  readonly disabled: boolean;
  readonly onSetRune: (
    itemId: number,
    socketIndex: number,
    runeName: string | null,
  ) => Promise<boolean>;
}

function runeSummary(catalogByName: ReadonlyMap<string, RuneOption>, name: string): string {
  const entry = catalogByName.get(name);
  const firstLine = entry?.slots[0]?.lines[0];
  if (firstLine === undefined || firstLine === "") {
    return name;
  }
  return `${name} — ${firstLine}`;
}

function parseRuneSelection(value: string): string | null {
  if (value === "") {
    return null;
  }
  return value;
}

/** `PoE` 2 rune and soul core socket selectors filtered by item compatibility. */
function RuneSocketControls({
  itemId,
  runes,
  compatibleRunes,
  catalog,
  disabled,
  onSetRune,
}: RuneSocketControlsProps): JSX.Element | undefined {
  if (runes.length === 0) {
    return undefined;
  }
  const catalogByName = new Map(catalog.map((entry) => [entry.name, entry]));
  const sockets = runes.map((current, index) => ({
    current,
    index,
    slotNumber: index + 1,
  }));
  return (
    <div className="item-control-section" aria-label="Rune sockets">
      <div className="item-control-title">Rune Sockets ({runes.length})</div>
      {compatibleRunes.length === 0 && (
        <p className="muted item-control-hint">
          Load PoE 2 game data to browse compatible runes and soul cores.
        </p>
      )}
      <div className="item-control-grid">
        {sockets.map(({ current, index, slotNumber }) => {
          const isUnlistedCurrent = current !== null && !compatibleRunes.includes(current);
          return (
            <label key={slotNumber} className="item-control-row">
              <span>Socket {slotNumber}</span>
              <select
                aria-label={`Rune socket ${slotNumber}`}
                value={current ?? ""}
                disabled={disabled}
                onChange={(event) => {
                  void onSetRune(itemId, index, parseRuneSelection(event.target.value));
                }}
              >
                <option value="">Empty</option>
                {isUnlistedCurrent && (
                  <option value={current}>{current} (incompatible / imported)</option>
                )}
                {compatibleRunes.map((name) => (
                  <option key={name} value={name}>
                    {runeSummary(catalogByName, name)}
                  </option>
                ))}
              </select>
            </label>
          );
        })}
      </div>
    </div>
  );
}

export { RuneSocketControls };
