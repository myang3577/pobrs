// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { MonsterFilter, MonsterSearchMode } from "./monster-filter";
import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { sortOptionsForGame } from "./monster-filter";

interface MonsterSearchControlsProps {
  readonly game: Game;
  readonly filter: MonsterFilter;
  readonly onChange: (filter: MonsterFilter) => void;
}

const SEARCH_MODES: readonly { readonly value: MonsterSearchMode; readonly label: string }[] = [
  { label: "Names", value: "names" },
  { label: "Skills", value: "skills" },
  { label: "Both", value: "both" },
];

/** Sort dropdown, search input, and search-mode dropdown above the available monsters list. */
function MonsterSearchControls({
  game,
  filter,
  onChange,
}: MonsterSearchControlsProps): JSX.Element {
  const sortOptions = sortOptionsForGame(game);
  return (
    <div className="monster-search-controls">
      <select
        aria-label="Sort monsters"
        value={filter.sortMode}
        onChange={(event) => {
          const { value } = event.target;
          const next = sortOptions.find((option) => option.value === value);
          if (next !== undefined) {
            onChange({ ...filter, sortMode: next.value });
          }
        }}
      >
        {sortOptions.map((option) => (
          <option key={option.value} value={option.value}>
            {option.label}
          </option>
        ))}
      </select>
      <div className="monster-search-row">
        <input
          type="search"
          aria-label="Search monsters"
          placeholder="Search"
          value={filter.query}
          onChange={(event) => {
            onChange({ ...filter, query: event.target.value });
          }}
        />
        <select
          aria-label="Search mode"
          value={filter.searchMode}
          onChange={(event) => {
            const { value } = event.target;
            const next = SEARCH_MODES.find((mode) => mode.value === value);
            if (next !== undefined) {
              onChange({ ...filter, searchMode: next.value });
            }
          }}
        >
          {SEARCH_MODES.map((mode) => (
            <option key={mode.value} value={mode.value}>
              {mode.label}
            </option>
          ))}
        </select>
      </div>
    </div>
  );
}

export { MonsterSearchControls };
