// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { AllocateActions } from "../AllocateActions";
import type { JSX } from "react";
import { Modal } from "../../../header/modals/Modal";
import type { NodeVariantView } from "../../../backend/types";
import { useState } from "react";
import { variantLabels } from "./variant-labels";

interface VariantPickerProps {
  readonly nodeName: string;
  readonly variants: readonly NodeVariantView[];
  /** The chosen variant, if the node has one. */
  readonly chosen: number | undefined;
  readonly onChoose: (effectId: number) => void;
  readonly onClose: () => void;
}

/**
 * The `Choose <node>` popup of upstream `PoE` 2 `TreeTab:ModifyVariantPopup`: a drop-down of the
 * variants that selects the chosen one, Allocate, and Cancel.
 */
function VariantPicker({
  nodeName,
  variants,
  chosen,
  onChoose,
  onClose,
}: VariantPickerProps): JSX.Element {
  const labels = variantLabels(variants);
  const [first] = variants;
  const [selected, setSelected] = useState(chosen ?? first?.effect_id);
  return (
    <Modal title={`Choose ${nodeName}`} onClose={onClose} closeButton={false}>
      <select
        aria-label="Variant"
        value={selected}
        onChange={(event) => {
          setSelected(Number(event.currentTarget.value));
        }}
      >
        {variants.map((variant, index) => (
          <option
            key={variant.effect_id}
            value={variant.effect_id}
            title={variant.stats.join("\n")}
          >
            {labels[index]}
          </option>
        ))}
      </select>
      <AllocateActions selected={selected} onAllocate={onChoose} onCancel={onClose} />
    </Modal>
  );
}

export { VariantPicker };
