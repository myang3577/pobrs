// Inline handlers are idiomatic React; DOM events are mutable.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { DatabaseKind } from "./UniqueFilterBar";
import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { useId } from "react";

const POE1_DATABASES: readonly (readonly [DatabaseKind, string])[] = [
  ["Unique", "Uniques"],
  ["Rare", "Rare Templates"],
  ["Viscera", "Viscera"],
];

const POE2_DATABASES: readonly (readonly [Exclude<DatabaseKind, "Viscera">, string])[] = [
  ["Unique", "Uniques"],
  ["Rare", "Rare Templates"],
];

function parsePoe1Database(value: string): DatabaseKind {
  const match = POE1_DATABASES.find(([kind]) => kind === value);
  if (match === undefined) {
    return "Unique";
  }
  const [kind] = match;
  return kind;
}

interface DatabaseSelectorProps {
  readonly game: Game;
  readonly activeDb: DatabaseKind;
  readonly onSelect: (kind: DatabaseKind) => void;
}

/**
 * Upstream "Import from:" selector: PoE 1 drop-down (`Uniques`, `Rare Templates`, `Viscera`) or
 * PoE 2 toggle buttons (`Uniques`, `Rare Templates`).
 */
function DatabaseSelector({ game, activeDb, onSelect }: DatabaseSelectorProps): JSX.Element {
  const selectId = useId();

  return (
    <div className="form-row item-db-selector">
      {game === "poe1" && (
        <>
          <label htmlFor={selectId}>Import from:</label>
          <select
            id={selectId}
            value={activeDb}
            onChange={(event) => {
              onSelect(parsePoe1Database(event.target.value));
            }}
          >
            {POE1_DATABASES.map(([kind, label]) => (
              <option key={kind} value={kind}>
                {label}
              </option>
            ))}
          </select>
        </>
      )}
      {game === "poe2" && (
        <>
          <span>Import from:</span>
          {POE2_DATABASES.map(([kind, label]) => (
            <button
              key={kind}
              type="button"
              aria-pressed={activeDb === kind}
              onClick={() => {
                onSelect(kind);
              }}
            >
              {label}
            </button>
          ))}
        </>
      )}
    </div>
  );
}

export { DatabaseSelector };
