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

/** The "Rune #i" drop-downs of upstream `PoE` 2 `ItemsTab`, with the runes that fit the item. */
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
      <div className="item-control-grid">
        {sockets.map(({ current, index, slotNumber }) => {
          const isUnlistedCurrent = current !== null && !compatibleRunes.includes(current);
          return (
            <label key={slotNumber} className="item-control-row">
              <span>Rune #{slotNumber}</span>
              <select
                aria-label={`Rune #${slotNumber}`}
                value={current ?? ""}
                disabled={disabled}
                onChange={(event) => {
                  void onSetRune(itemId, index, parseRuneSelection(event.target.value));
                }}
              >
                <option value="">None</option>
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
