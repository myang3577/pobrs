// Inline handlers are idiomatic React; catalyst quality bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable unicorn/no-null */

// Props carry readonly craft state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemCraftPatch, ItemCraftState } from "../../../../../backend/types";
import type { JSX } from "react";
import { QualityInput } from "../QualityInput";

/** Catalyst names, with the modifiers that each one scales. */
const CATALYSTS: Readonly<Record<Game, readonly (readonly [name: string, scales: string])[]>> = {
  poe1: [
    ["Abrasive", "Attack"],
    ["Accelerating", "Speed"],
    ["Dextral", "Suffix"],
    ["Fertile", "Life and Mana"],
    ["Imbued", "Caster"],
    ["Intrinsic", "Attribute"],
    ["Noxious", "Physical and Chaos"],
    ["Prismatic", "Resistance"],
    ["Sinistral", "Prefix"],
    ["Tempering", "Defence"],
    ["Turbulent", "Elemental"],
    ["Unstable", "Critical"],
  ],
  poe2: [
    ["Flesh", "Life"],
    ["Neural", "Mana"],
    ["Carapace", "Defence"],
    ["Uul-Netol's", "Physical"],
    ["Xoph's", "Fire"],
    ["Tul's", "Cold"],
    ["Esh's", "Lightning"],
    ["Chayula's", "Chaos"],
    ["Reaver", "Attack"],
    ["Sibilant", "Caster"],
    ["Skittering", "Speed"],
    ["Adaptive", "Attribute"],
    ["Necrotic", "Minion"],
  ],
};

const MAX_QUALITY: Readonly<Record<Game, number>> = { poe1: 20, poe2: 50 };

/** Breach Rings of `PoE` 2 hold more catalyst quality than other jewellery. */
function fullQuality(game: Game, baseName: string): number {
  if (game === "poe2" && baseName === "Breach Ring") {
    return 50;
  }
  return 20;
}

interface CatalystSectionProps {
  readonly game: Game;
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** Catalyst selector and catalyst quality input. */
function CatalystSection({
  game,
  craftState,
  disabled,
  onPatch,
}: CatalystSectionProps): JSX.Element {
  const full = fullQuality(game, craftState.base_name);
  function handleCatalystChange(nextValue: string): void {
    if (nextValue === "") {
      void onPatch({ catalyst: null });
      return;
    }
    void onPatch({
      catalyst: nextValue,
      catalyst_quality: craftState.catalyst_quality ?? full,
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
            {CATALYSTS[game].map(([name, scales]) => (
              <option key={name} value={name}>
                {name} ({scales})
              </option>
            ))}
          </select>
        </label>
        {craftState.catalyst !== null && (
          <QualityInput
            label="Catalyst Quality"
            ariaLabel="Catalyst quality"
            value={craftState.catalyst_quality}
            fallback={full}
            max={MAX_QUALITY[game]}
            disabled={disabled}
            onCommit={async (quality) => onPatch({ catalyst_quality: quality })}
          />
        )}
      </div>
    </div>
  );
}

export { CatalystSection };
