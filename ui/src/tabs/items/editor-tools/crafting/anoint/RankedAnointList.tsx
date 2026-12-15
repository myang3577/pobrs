// Inline handlers are idiomatic React; slice starts at 0.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly ranking entry lists.

import { MAX_ANOINT_RESULTS, formatDeltaText } from "./use-anoint-ranking";
import type { AnointRankEntry } from "../../../../../backend/types";
import type { JSX } from "react";
import { OilRecipeChips } from "../../../../../assets/ui-art/OilRecipeChips";

interface RankedAnointListProps {
  readonly entries: readonly AnointRankEntry[];
  /** The chosen notable. */
  readonly selected: string | undefined;
  readonly disabled: boolean;
  readonly onSelect: (name: string) => void;
}

/** Ranked list of anointable notables with oil/emotion recipe chips and impact delta badges. */
function RankedAnointList({
  entries,
  selected,
  disabled,
  onSelect,
}: RankedAnointListProps): JSX.Element {
  return (
    <ul className="craft-picker-list" aria-label="Ranked anoint options">
      {entries.slice(0, MAX_ANOINT_RESULTS).map((entry) => {
        const badge = formatDeltaText(entry);
        return (
          <li key={entry.node_id}>
            <button
              type="button"
              className="craft-picker-option anoint-ranked-option"
              aria-pressed={entry.name === selected}
              disabled={disabled}
              onClick={() => {
                onSelect(entry.name);
              }}
            >
              <span className="anoint-option-header">
                <strong>{entry.name}</strong>
                <span
                  className="stat-delta"
                  data-direction={badge.direction}
                  aria-label="Anoint impact delta"
                >
                  {badge.text}
                </span>
              </span>
              {entry.recipe.length > 0 && (
                <span className="anoint-recipe" aria-label="Anoint recipe">
                  <OilRecipeChips recipe={entry.recipe} />
                </span>
              )}
              {entry.stats.length > 0 && (
                <span className="muted anoint-option-stats">{entry.stats.join("; ")}</span>
              )}
            </button>
          </li>
        );
      })}
    </ul>
  );
}

export { RankedAnointList };
