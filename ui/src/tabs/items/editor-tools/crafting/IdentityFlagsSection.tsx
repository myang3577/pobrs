// Inline handlers are idiomatic React; rarity/quality bounds read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly craft state.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, ItemCraftPatch, ItemCraftState } from "../../../../backend/types";
import { FlagsSection } from "./FlagsSection";
import type { JSX } from "react";
import { QualityInput } from "./QualityInput";
import { useState } from "react";

const CRAFT_RARITIES: readonly { readonly value: string; readonly label: string }[] = [
  { label: "Normal", value: "NORMAL" },
  { label: "Magic", value: "MAGIC" },
  { label: "Rare", value: "RARE" },
  { label: "Unique", value: "UNIQUE" },
];

function isNamedRarity(rarity: string): boolean {
  return rarity === "RARE" || rarity === "UNIQUE" || rarity === "RELIC";
}

function rarityValueOf(rarity: string): string {
  if (CRAFT_RARITIES.some((entry) => entry.value === rarity)) {
    return rarity;
  }
  return "UNIQUE";
}

interface IdentityFlagsSectionProps {
  readonly game: Game;
  readonly craftState: ItemCraftState;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** Rarity, item name, quality (`0..=30`), and Corrupted / Twice Corrupted / Mirrored flags. */
function IdentityFlagsSection({
  game,
  craftState,
  disabled,
  onPatch,
}: IdentityFlagsSectionProps): JSX.Element {
  const [nameDraft, setNameDraft] = useState(craftState.name);
  const [trackedName, setTrackedName] = useState(craftState.name);
  if (trackedName !== craftState.name) {
    setTrackedName(craftState.name);
    setNameDraft(craftState.name);
  }

  async function commitName(): Promise<void> {
    const trimmed = nameDraft.trim();
    if (trimmed !== "" && trimmed !== craftState.name) {
      const ok = await onPatch({ name: trimmed });
      if (!ok) {
        setNameDraft(craftState.name);
      }
      return;
    }
    setNameDraft(craftState.name);
  }

  return (
    <>
      <div className="craft-row">
        <label className="item-control-row">
          <span>Rarity</span>
          <select
            aria-label="Item rarity"
            value={rarityValueOf(craftState.rarity)}
            disabled={disabled}
            onChange={(event) => {
              void onPatch({ rarity: event.target.value });
            }}
          >
            {CRAFT_RARITIES.map((entry) => (
              <option key={entry.value} value={entry.value}>
                {entry.label}
              </option>
            ))}
          </select>
        </label>
        {isNamedRarity(craftState.rarity) && (
          <label className="item-control-row">
            <span>Name</span>
            <input
              type="text"
              aria-label="Item name"
              value={nameDraft}
              disabled={disabled}
              onChange={(event) => {
                setNameDraft(event.target.value);
              }}
              onBlur={() => {
                void commitName();
              }}
              onKeyDown={(event) => {
                if (event.key === "Enter") {
                  event.preventDefault();
                  void commitName();
                }
              }}
            />
          </label>
        )}
        <QualityInput
          label="Quality"
          ariaLabel="Item quality"
          value={craftState.quality}
          fallback={0}
          max={30}
          disabled={disabled}
          onCommit={async (quality) => onPatch({ quality })}
        />
        <button
          type="button"
          disabled={disabled || craftState.quality === 20}
          aria-label="Set quality to 20"
          onClick={() => {
            void onPatch({ quality: 20 });
          }}
        >
          +20%
        </button>
      </div>
      <FlagsSection game={game} craftState={craftState} disabled={disabled} onPatch={onPatch} />
    </>
  );
}

export { IdentityFlagsSection };
