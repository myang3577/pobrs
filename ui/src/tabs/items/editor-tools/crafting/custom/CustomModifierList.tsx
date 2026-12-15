// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Modifier lines are read-only; the rule still flags them.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemCraftPatch, TaggedModLine } from "../../../../../backend/types";
import type { JSX } from "react";

/** The labels of the modifiers that upstream lists, by tag. */
const LABELS: Readonly<Record<string, string>> = {
  crafted: "Crafted:",
  crucible: "Crucible:",
  custom: "Custom:",
};

const NONE = 0;

interface CustomModifierListProps {
  readonly mods: readonly TaggedModLine[];
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/**
 * The crafted, Crucible, and custom modifiers of the item, each with a Remove button (upstream
 * `ItemsTabClass:UpdateCustomControls`).
 */
function CustomModifierList({
  mods,
  disabled,
  onPatch,
}: CustomModifierListProps): JSX.Element | undefined {
  const listed = mods
    .map((mod, index) => ({ index, label: LABELS[mod.tag], mod }))
    .filter((row) => row.label !== undefined);
  if (listed.length === NONE) {
    return undefined;
  }
  return (
    <ul className="craft-mod-list" aria-label="Custom modifiers">
      {listed.map(({ index, label, mod }) => (
        <li key={`${String(index)}:${mod.text}`} className="craft-mod-row">
          <button
            type="button"
            disabled={disabled}
            aria-label={`Remove ${mod.text}`}
            onClick={() => {
              void onPatch({ remove_mod_index: index });
            }}
          >
            Remove
          </button>
          <span className="craft-label">{label}</span>
          <span className="craft-mod-text">{mod.text}</span>
        </li>
      ))}
    </ul>
  );
}

export { CustomModifierList };
