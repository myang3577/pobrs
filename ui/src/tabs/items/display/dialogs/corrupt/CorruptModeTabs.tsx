// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { CorruptMode } from "../../../../../backend/types";
import type { JSX } from "react";

interface CorruptModeTabsProps {
  readonly mode: CorruptMode;
  readonly primaryTabLabel: string;
  readonly onSelect: (next: CorruptMode) => void;
}

/** Implicits/Enchants vs Roll Ranges mode switcher on Unique/Relic items. */
function CorruptModeTabs({ mode, primaryTabLabel, onSelect }: CorruptModeTabsProps): JSX.Element {
  return (
    <div className="craft-row corrupt-mode-tabs" role="tablist" aria-label="Corrupt mode">
      <button
        type="button"
        role="tab"
        aria-selected={mode === "implicits"}
        onClick={() => {
          onSelect("implicits");
        }}
      >
        {primaryTabLabel}
      </button>
      <button
        type="button"
        role="tab"
        aria-selected={mode === "roll_ranges"}
        onClick={() => {
          onSelect("roll_ranges");
        }}
      >
        Roll Ranges
      </button>
    </div>
  );
}

export { CorruptModeTabs };
