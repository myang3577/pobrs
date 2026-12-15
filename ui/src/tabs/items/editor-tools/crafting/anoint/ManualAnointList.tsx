// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly tree notable arrays.

import type { AnointOption } from "./tree-notables";
import type { JSX } from "react";
import { OilRecipeChips } from "../../../../../assets/ui-art/OilRecipeChips";

const EMPTY_LENGTH = 0;

interface ManualAnointListProps {
  readonly matches: readonly AnointOption[];
  /** The chosen notable. */
  readonly selected: string | undefined;
  readonly disabled: boolean;
  readonly onSelect: (name: string) => void;
}

/** Search-filtered list of passive tree notables. A click chooses the notable to anoint. */
function ManualAnointList({
  matches,
  selected,
  disabled,
  onSelect,
}: ManualAnointListProps): JSX.Element {
  return (
    <ul className="craft-picker-list" aria-label="Anoint notable options">
      {matches.map((node) => (
        <li key={node.id}>
          <button
            type="button"
            className="craft-picker-option"
            aria-pressed={node.name === selected}
            disabled={disabled}
            onClick={() => {
              onSelect(node.name);
            }}
          >
            <strong>{node.name}</strong>
            {node.recipe !== undefined && node.recipe.length > EMPTY_LENGTH && (
              <span className="anoint-recipe" aria-label="Anoint recipe">
                {" "}
                <OilRecipeChips recipe={node.recipe} />
              </span>
            )}
            {node.stats.length > EMPTY_LENGTH && (
              <span className="muted"> — {node.stats.join("; ")}</span>
            )}
          </button>
        </li>
      ))}
    </ul>
  );
}

export { ManualAnointList };
