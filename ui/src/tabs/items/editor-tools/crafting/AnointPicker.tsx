// Inline handlers are idiomatic React; option slices read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable unicorn/no-null */

// Props carry readonly tree notable arrays.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useMemo, useState } from "react";
import type { AnointOption } from "./tree-notables";
import type { JSX } from "react";

const MAX_ANOINT_RESULTS = 25;

interface AnointPickerProps {
  readonly anoint: string | null;
  readonly notables: readonly AnointOption[];
  readonly disabled: boolean;
  readonly onChange: (notable: string | null) => Promise<boolean>;
}

/** Searchable notable picker for item Anoint / Instill (`Allocates <Notable>`). */
function AnointPicker({ anoint, notables, disabled, onChange }: AnointPickerProps): JSX.Element {
  const [query, setQuery] = useState("");
  const matches = useMemo(() => {
    const needle = query.trim().toLowerCase();
    if (needle === "") {
      return [];
    }
    return notables
      .filter(
        (node) =>
          node.name.toLowerCase().includes(needle) ||
          node.stats.some((stat) => stat.toLowerCase().includes(needle)),
      )
      .slice(0, MAX_ANOINT_RESULTS);
  }, [notables, query]);

  async function selectNotable(name: string): Promise<void> {
    if (await onChange(name)) {
      setQuery("");
    }
  }

  return (
    <div className="craft-subsection" aria-label="Anoint notable">
      <div className="craft-row">
        <span className="craft-label">Anoint</span>
        <span className="craft-current">{anoint ?? "None"}</span>
        {anoint !== null && (
          <button
            type="button"
            disabled={disabled}
            aria-label="Clear anoint"
            onClick={() => {
              void onChange(null);
            }}
          >
            Clear
          </button>
        )}
      </div>
      {notables.length === 0 && (
        <p className="muted item-control-hint">Load game data to search passive tree notables.</p>
      )}
      {notables.length > 0 && (
        <>
          <input
            type="search"
            aria-label="Search anoint notable"
            placeholder="Search notable by name or stat..."
            value={query}
            disabled={disabled}
            onChange={(event) => {
              setQuery(event.target.value);
            }}
          />
          {query.trim() !== "" && matches.length === 0 && (
            <p className="muted item-control-hint">No matching notables.</p>
          )}
          {matches.length > 0 && (
            <ul className="craft-picker-list" aria-label="Anoint notable options">
              {matches.map((node) => (
                <li key={node.id}>
                  <button
                    type="button"
                    className="craft-picker-option"
                    disabled={disabled}
                    onClick={() => {
                      void selectNotable(node.name);
                    }}
                  >
                    <strong>{node.name}</strong>
                    {node.stats.length > 0 && (
                      <span className="muted"> — {node.stats.join("; ")}</span>
                    )}
                  </button>
                </li>
              ))}
            </ul>
          )}
        </>
      )}
    </div>
  );
}

export { AnointPicker };
