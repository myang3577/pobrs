// Inline handlers are idiomatic React; influence limits read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly craft state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemCraftPatch, ItemCraftState } from "../../../../../backend/types";
import type { JSX } from "react";

const INFLUENCES: readonly string[] = [
  "Shaper",
  "Elder",
  "Crusader",
  "Redeemer",
  "Hunter",
  "Warlord",
  "Searing Exarch",
  "Eater of Worlds",
];

function chipClassName(selected: boolean): string {
  if (selected) {
    return "craft-chip craft-chip-active";
  }
  return "craft-chip";
}

interface InfluenceSectionProps {
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** `PoE` 1 influences (up to 2) and Synthesised toggle. */
function InfluenceSection({ craftState, disabled, onPatch }: InfluenceSectionProps): JSX.Element {
  function toggleInfluence(name: string): void {
    if (disabled) {
      return;
    }
    if (craftState.influences.includes(name)) {
      void onPatch({ influences: craftState.influences.filter((entry) => entry !== name) });
      return;
    }
    if (craftState.influences.length < 2) {
      void onPatch({ influences: [...craftState.influences, name] });
    }
  }

  return (
    <div className="craft-subsection" aria-label="Influence controls">
      <div className="craft-row">
        <span className="craft-label">Influences ({craftState.influences.length}/2)</span>
        <label className="craft-checkbox">
          <input
            type="checkbox"
            checked={craftState.synthesised}
            disabled={disabled}
            onChange={(event) => {
              void onPatch({ synthesised: event.target.checked });
            }}
          />
          Synthesised
        </label>
      </div>
      <div className="craft-chip-grid" role="group" aria-label="Item influences">
        {INFLUENCES.map((name) => {
          const selected = craftState.influences.includes(name);
          const atLimit = !selected && craftState.influences.length >= 2;
          return (
            <button
              key={name}
              type="button"
              className={chipClassName(selected)}
              aria-pressed={selected}
              disabled={disabled || atLimit}
              onClick={() => {
                toggleInfluence(name);
              }}
            >
              {name}
            </button>
          );
        })}
      </div>
    </div>
  );
}

export { InfluenceSection };
