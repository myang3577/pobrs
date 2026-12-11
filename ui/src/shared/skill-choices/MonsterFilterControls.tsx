// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { Game } from "../../backend/types";
import type { JSX } from "react";
import { MONSTER_CATEGORIES } from "./monster-filter";
import type { MonsterFilter } from "./monster-filter";
import type { MonsterLibrary } from "../../backend/types/skill-choices";

interface MonsterFilterControlsProps {
  readonly game: Game;
  readonly library: MonsterLibrary;
  readonly filter: MonsterFilter;
  readonly onChange: (filter: MonsterFilter) => void;
}

/** Search box, category list, and check boxes of a monster library. */
function MonsterFilterControls({
  game,
  library,
  filter,
  onChange,
}: MonsterFilterControlsProps): JSX.Element {
  return (
    <div className="form-row">
      <input
        type="search"
        aria-label="Search monsters"
        placeholder="Search name or area..."
        value={filter.query}
        onChange={(event) => {
          onChange({ ...filter, query: event.target.value });
        }}
      />
      {library === "spectres" && (
        <select
          aria-label="Monster category"
          value={filter.category}
          onChange={(event) => {
            const { value } = event.target;
            const category = MONSTER_CATEGORIES.find((entry) => entry === value);
            onChange({ ...filter, category: category ?? "all" });
          }}
        >
          <option value="all">All</option>
          {MONSTER_CATEGORIES.map((category) => (
            <option key={category} value={category}>
              {category}
            </option>
          ))}
        </select>
      )}
      <label className="check" title="Without it, the list shows only recommended monsters.">
        <input
          type="checkbox"
          checked={filter.showAll}
          onChange={(event) => {
            onChange({ ...filter, showAll: event.target.checked });
          }}
        />{" "}
        Show All
      </label>
      {game === "poe1" && (
        <label className="check" title="Shows only itemised corpses that players trade.">
          <input
            type="checkbox"
            checked={filter.corpsesOnly}
            onChange={(event) => {
              onChange({ ...filter, corpsesOnly: event.target.checked });
            }}
          />{" "}
          Corpses Only
        </label>
      )}
    </div>
  );
}

export { MonsterFilterControls };
