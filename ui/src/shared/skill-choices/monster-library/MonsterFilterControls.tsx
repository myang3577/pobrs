// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { MONSTER_CATEGORIES } from "./monster-filter";
import type { MonsterFilter } from "./monster-filter";
import type { MonsterLibrary } from "../../../backend/types/skill-choices";

interface MonsterFilterControlsProps {
  readonly game: Game;
  readonly library: MonsterLibrary;
  readonly filter: MonsterFilter;
  readonly onChange: (filter: MonsterFilter) => void;
}

function showAllLabel(game: Game, library: MonsterLibrary): string {
  if (game === "poe1") {
    return "Show All:";
  }
  if (library === "beasts") {
    return "Show All Beasts:";
  }
  return "Show All Spectres:";
}

/** Checkboxes below the available monsters list (`Corpse Only:`, `Show All:`, 6 categories). */
function MonsterFilterControls({
  game,
  library,
  filter,
  onChange,
}: MonsterFilterControlsProps): JSX.Element {
  const allLabel = showAllLabel(game, library);
  return (
    <div className="monster-filter-controls">
      <div className="monster-filter-flags">
        {game === "poe1" && (
          <label
            className="check"
            title="Hide Spectres found in Acts or Maps and only show Itemised Corpses obtainable through trade or Rituals."
          >
            <span>Corpse Only:</span>
            <input
              type="checkbox"
              checked={filter.corpsesOnly}
              onChange={(event) => {
                onChange({ ...filter, corpsesOnly: event.target.checked });
              }}
            />
          </label>
        )}
        <label
          className="check"
          title="By default only recommended Spectres are shown. Enable this box to show all Spectres."
        >
          <span>{allLabel}</span>
          <input
            type="checkbox"
            checked={filter.showAll}
            onChange={(event) => {
              onChange({ ...filter, showAll: event.target.checked });
            }}
          />
        </label>
      </div>
      {library === "spectres" && (
        <div className="monster-category-checks" role="group" aria-label="Monster categories">
          {MONSTER_CATEGORIES.map((category) => (
            <label key={category} className="check" title={category}>
              <input
                type="checkbox"
                checked={filter.categories[category]}
                onChange={(event) => {
                  onChange({
                    ...filter,
                    categories: { ...filter.categories, [category]: event.target.checked },
                  });
                }}
              />
              <span>{category}</span>
            </label>
          ))}
        </div>
      )}
    </div>
  );
}

export { MonsterFilterControls };
