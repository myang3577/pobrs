// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly craft state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemCraftPatch, ItemCraftState } from "../../../../backend/types";
import type { JSX } from "react";

interface FlagsSectionProps {
  readonly game: Game;
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** Corrupted, `PoE` 2 Twice Corrupted, and Mirrored checkboxes for item crafting. */
function FlagsSection({ game, craftState, disabled, onPatch }: FlagsSectionProps): JSX.Element {
  return (
    <div className="craft-row" role="group" aria-label="Item flags">
      <label className="craft-checkbox">
        <input
          type="checkbox"
          checked={craftState.corrupted}
          disabled={disabled}
          onChange={(event) => {
            void onPatch({ corrupted: event.target.checked });
          }}
        />
        Corrupted
      </label>
      {game === "poe2" && (
        <label className="craft-checkbox">
          <input
            type="checkbox"
            checked={craftState.twice_corrupted}
            disabled={disabled}
            onChange={(event) => {
              void onPatch({ twice_corrupted: event.target.checked });
            }}
          />
          Twice Corrupted
        </label>
      )}
      <label className="craft-checkbox">
        <input
          type="checkbox"
          checked={craftState.mirrored}
          disabled={disabled}
          onChange={(event) => {
            void onPatch({ mirrored: event.target.checked });
          }}
        />
        Mirrored
      </label>
    </div>
  );
}

export { FlagsSection };
