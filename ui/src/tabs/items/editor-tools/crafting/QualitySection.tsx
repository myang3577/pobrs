// Inline handlers are idiomatic React; quality bounds read clearer as literals.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import type { ItemCraftPatch } from "../../../../backend/types";
import type { JSX } from "react";
import { QualityInput } from "./QualityInput";

interface QualitySectionProps {
  readonly quality: number | null;
  readonly disabled: boolean;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/** The "Quality:" box of the item (upstream `displayItemQuality`). */
function QualitySection({ quality, disabled, onPatch }: QualitySectionProps): JSX.Element {
  return (
    <div className="craft-row">
      <div className="item-control-row">
        <span>Quality:</span>
        <QualityInput
          ariaLabel="Item quality"
          value={quality}
          fallback={0}
          max={30}
          disabled={disabled}
          onCommit={async (value) => onPatch({ quality: value })}
        />
      </div>
    </div>
  );
}

export { QualitySection };
