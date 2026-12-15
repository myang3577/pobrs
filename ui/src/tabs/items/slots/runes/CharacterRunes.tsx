// Inline handlers are idiomatic React. A null payload empties the slot.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop, unicorn/no-null */

// Props carry readonly rune catalogs.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CharacterRuneOption, CharacterRuneSlot } from "../../../../backend/types";
import type { JSX } from "react";

const RUNE_LABELS: Readonly<Record<string, string>> = {
  "Body Armour Rune #1": "Body Rune 1",
  "Body Armour Rune #2": "Body Rune 2",
  "Boots Rune #1": "Boots Rune 1",
  "Gloves Rune #1": "Gloves Rune 1",
  "Helmet Rune #1": "Helmet Rune 1",
};

interface CharacterRunesProps {
  readonly slots: readonly CharacterRuneSlot[];
  readonly onSetRune: (slot: string, runeName: string | null) => Promise<boolean>;
}

const NO_SLOTS = 0;

function optionLabel({ lines, name }: CharacterRuneOption): string {
  return [name, lines.join(", ")].filter((part) => part !== "").join(" — ");
}

function runeOf(value: string): string | null {
  if (value === "") {
    return null;
  }
  return value;
}

/** Rune selectors of the rune slots of a `PoE` 2 character. */
function CharacterRunes({ slots, onSetRune }: CharacterRunesProps): JSX.Element | undefined {
  if (slots.length === NO_SLOTS) {
    return undefined;
  }
  return (
    <div role="group" aria-label="Character runes">
      {slots.map(({ options, rune, slot }) => {
        const label = RUNE_LABELS[slot] ?? slot;
        const unlisted = rune !== null && options.every((option) => option.name !== rune);
        return (
          <label key={slot} className="slot-select-row">
            <span>{label}:</span>
            <select
              aria-label={label}
              value={rune ?? ""}
              onChange={({ target }) => {
                void onSetRune(slot, runeOf(target.value));
              }}
            >
              <option value="">None</option>
              {unlisted && <option value={rune}>{rune} (does not fit)</option>}
              {options.map((option) => (
                <option key={option.name} value={option.name}>
                  {optionLabel(option)}
                </option>
              ))}
            </select>
          </label>
        );
      })}
    </div>
  );
}

export { CharacterRunes };
