// Inline handlers are idiomatic React. Upstream numbers its two drop-downs from 1.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly craft state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemCraftPatch, ItemCraftState } from "../../../../../backend/types";
import type { JSX } from "react";

/** The tooltip of both influence drop-downs (upstream `influenceTipText`). */
const INFLUENCE_TIP =
  "Selecting an influence here will also allow the modifier dropdowns to contain influenced mods.";

const NO_INFLUENCE = "";
const PICKS: readonly number[] = [0, 1];

interface InfluenceSectionProps {
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** The influences of the item, in the order of the drop-down entries. */
function pickedInfluences(craftState: ItemCraftState): readonly string[] {
  return craftState.influence_options.filter((name) => craftState.influences.includes(name));
}

/** The two "Influence" drop-downs of a `PoE` 1 item (upstream `displayItemInfluence`). */
function InfluenceSection({ craftState, disabled, onPatch }: InfluenceSectionProps): JSX.Element {
  const picked = pickedInfluences(craftState);

  function choose(index: number, name: string): void {
    const next = PICKS.map((pick) => {
      if (pick === index) {
        return name;
      }
      return picked[pick] ?? NO_INFLUENCE;
    }).filter((entry, pick, all) => entry !== NO_INFLUENCE && all.indexOf(entry) === pick);
    void onPatch({ influences: next });
  }

  return (
    <div className="craft-row" role="group" aria-label="Influence controls">
      {PICKS.map((pick) => (
        <select
          key={pick}
          aria-label={`Influence ${String(pick + 1)}`}
          title={INFLUENCE_TIP}
          value={picked[pick] ?? NO_INFLUENCE}
          disabled={disabled}
          onChange={(event) => {
            choose(pick, event.target.value);
          }}
        >
          <option value={NO_INFLUENCE}>Influence</option>
          {craftState.influence_options.map((name) => (
            <option key={name} value={name}>
              {name}
            </option>
          ))}
        </select>
      ))}
    </div>
  );
}

export { InfluenceSection };
