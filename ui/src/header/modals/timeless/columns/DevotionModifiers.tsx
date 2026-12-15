// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import type { SavedTimelessFinder } from "../../../../backend/types";

/** The saved position of the first entry of a list. */
const FIRST_POSITION = 1;

/** Upstream's `devotionVariants`, in list order. The build saves the position, from 1. */
const DEVOTION_MODIFIERS = [
  "Any",
  "Totem Damage",
  "Brand Damage",
  "Channelling Damage",
  "Area Damage",
  "Elemental Damage",
  "Elemental Resistances",
  "Effect of non-Damaging Ailments",
  "Elemental Ailment Duration",
  "Duration of Curses",
  "Minion Attack and Cast Speed",
  "Minions Accuracy Rating",
  "Mana Regen",
  "Mana Cost (legacy)",
  "Mana Cost Efficiency",
  "Non-Curse Aura Effect",
  "Defences from Shield",
] as const;

type DevotionField = "devotion_variant1" | "devotion_variant2";

/** `Devotion modifiers:` of Militant Faith: the two modifiers of the jewel that a seed makes. */
function DevotionModifiers({
  saved,
  onSave,
}: {
  readonly saved: SavedTimelessFinder;
  readonly onSave: (fields: Partial<SavedTimelessFinder>) => void;
}): JSX.Element {
  const fields: readonly (readonly [DevotionField, string])[] = [
    ["devotion_variant1", "First Devotion modifier"],
    ["devotion_variant2", "Second Devotion modifier"],
  ];
  return (
    <div className="timeless-column-group">
      <span>Devotion modifiers:</span>
      {fields.map(([field, label]) => (
        <select
          key={field}
          aria-label={label}
          value={saved[field]}
          onChange={(event) => {
            onSave({ [field]: Number(event.currentTarget.value) });
          }}
        >
          {DEVOTION_MODIFIERS.map((name, index) => (
            <option key={name} value={index + FIRST_POSITION}>
              {name}
            </option>
          ))}
        </select>
      ))}
    </div>
  );
}

export { DevotionModifiers };
