// Inline handlers are idiomatic React; option counts and null payloads mirror IPC.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly variant option arrays.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ItemControlsMeta } from "../../../backend/types";
import type { JSX } from "react";

interface VariantControlProps {
  readonly itemId: number;
  readonly controls: ItemControlsMeta;
  readonly disabled: boolean;
  readonly onSetVariant: (itemId: number, variant: number) => Promise<boolean>;
}

function selectedValueOf(selected: number | null): string {
  if (selected === null) {
    return "";
  }
  return String(selected);
}

/** Primary item variant selector, with notices for grouped, versioned, or alternate variants. */
function VariantControl({
  itemId,
  controls,
  disabled,
  onSetVariant,
}: VariantControlProps): JSX.Element | undefined {
  if (
    controls.variant_options.length === 0 &&
    !controls.uses_variant_groups &&
    !controls.has_base_variants
  ) {
    return undefined;
  }
  if (controls.uses_variant_groups) {
    return (
      <div className="item-control-section" aria-label="Item variants">
        <div className="item-control-title">Variant</div>
        <p className="muted item-control-hint">
          Uses versioned or grouped variants. Edit the raw item text to change version or group
          selections.
        </p>
      </div>
    );
  }
  return (
    <div className="item-control-section" aria-label="Item variants">
      {controls.variant_options.length > 0 && (
        <label className="item-control-row">
          <span>Variant</span>
          <select
            aria-label="Primary item variant"
            value={selectedValueOf(controls.selected_variant)}
            disabled={disabled}
            onChange={(event) => {
              const next = Math.trunc(Number(event.target.value));
              if (Number.isFinite(next)) {
                void onSetVariant(itemId, next);
              }
            }}
          >
            {controls.variant_options.map((opt) => (
              <option key={opt.id} value={String(opt.id)}>
                {opt.label}
              </option>
            ))}
          </select>
        </label>
      )}
      {controls.has_alt_variants && (
        <p className="muted item-control-hint">
          Alternate variant selections are preserved when switching the primary variant.
        </p>
      )}
      {controls.has_base_variants && (
        <p className="muted item-control-hint">
          Base variants are preserved; edit raw item text to change Selected Base Variant.
        </p>
      )}
    </div>
  );
}

export { VariantControl };
