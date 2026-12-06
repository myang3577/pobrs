// Inline handlers are idiomatic React; catalyst quality bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable unicorn/no-null */

// Props carry readonly craft state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemCraftPatch, ItemCraftState } from "../../../../backend/types";
import type { JSX } from "react";
import { QualityInput } from "./QualityInput";

const CATALYSTS: readonly string[] = [
  "Abrasive",
  "Accelerating",
  "Dextral",
  "Fertile",
  "Imbued",
  "Intrinsic",
  "Noxious",
  "Prismatic",
  "Sinistral",
  "Tempering",
  "Turbulent",
  "Unstable",
];

interface CatalystSectionProps {
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** `PoE` 1 jewellery catalyst selector and `0..=20` catalyst quality input. */
function CatalystSection({ craftState, disabled, onPatch }: CatalystSectionProps): JSX.Element {
  function handleCatalystChange(nextValue: string): void {
    if (nextValue === "") {
      void onPatch({ catalyst: null });
      return;
    }
    void onPatch({
      catalyst: nextValue,
      catalyst_quality: craftState.catalyst_quality ?? 20,
    });
  }

  return (
    <div className="craft-subsection" aria-label="Catalyst controls">
      <div className="craft-row">
        <label className="item-control-row">
          <span>Catalyst</span>
          <select
            aria-label="Item catalyst"
            value={craftState.catalyst ?? ""}
            disabled={disabled}
            onChange={(event) => {
              handleCatalystChange(event.target.value);
            }}
          >
            <option value="">None</option>
            {CATALYSTS.map((name) => (
              <option key={name} value={name}>
                {name}
              </option>
            ))}
          </select>
        </label>
        {craftState.catalyst !== null && (
          <QualityInput
            label="Catalyst Quality"
            ariaLabel="Catalyst quality"
            value={craftState.catalyst_quality}
            fallback={20}
            max={20}
            disabled={disabled}
            onCommit={(quality) => {
              void onPatch({ catalyst_quality: quality });
            }}
          />
        )}
      </div>
    </div>
  );
}

export { CatalystSection };
