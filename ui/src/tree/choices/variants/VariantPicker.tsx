// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { ChoicePanel } from "../ChoicePanel";
import type { JSX } from "react";
import type { NodeVariantView } from "../../../backend/types";
import { variantLabels } from "./variant-labels";

interface VariantPickerProps {
  readonly nodeName: string;
  readonly variants: readonly NodeVariantView[];
  /** The chosen variant, if the node has one. */
  readonly chosen: number | undefined;
  readonly onChoose: (effectId: number) => void;
  readonly onClose: () => void;
}

/** Chooses the variant of a multiple-choice variant node and allocates the node. */
function VariantPicker({
  nodeName,
  variants,
  chosen,
  onChoose,
  onClose,
}: VariantPickerProps): JSX.Element {
  const labels = variantLabels(variants);
  return (
    <ChoicePanel label="Choose variant" title={`Choose ${nodeName}`} onClose={onClose}>
      <ul className="mastery-options">
        {variants.map((variant, index) => (
          <li key={variant.effect_id}>
            <button
              type="button"
              className="mastery-option"
              aria-pressed={variant.effect_id === chosen}
              title={variant.stats.join("\n")}
              onClick={() => {
                onChoose(variant.effect_id);
              }}
            >
              {labels[index]}
            </button>
          </li>
        ))}
      </ul>
    </ChoicePanel>
  );
}

export { VariantPicker };
