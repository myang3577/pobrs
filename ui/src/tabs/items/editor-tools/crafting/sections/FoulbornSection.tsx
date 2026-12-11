// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly modifiers.

import type { FoulbornMod, ItemCraftPatch } from "../../../../../backend/types";
import type { JSX } from "react";

interface FoulbornSectionProps {
  readonly mods: readonly FoulbornMod[];
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

const NONE = 0;

/** A checkbox for each modifier of a unique item that has a Foulborn form. */
function FoulbornSection({
  mods,
  disabled,
  onPatch,
}: FoulbornSectionProps): JSX.Element | undefined {
  if (mods.length === NONE) {
    return undefined;
  }
  return (
    <div className="craft-subsection" role="group" aria-label="Foulborn modifiers">
      <span className="craft-label">Foulborn</span>
      {mods.map(({ active, mutated, original }, index) => (
        <label key={mutated} className="craft-checkbox" title={`In place of: ${original}`}>
          <input
            type="checkbox"
            checked={active}
            disabled={disabled}
            onChange={() => {
              void onPatch({ foulborn: { active: !active, index } });
            }}
          />
          {mutated}
        </label>
      ))}
    </div>
  );
}

export { FoulbornSection };
