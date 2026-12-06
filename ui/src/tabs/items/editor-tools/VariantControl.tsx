// Inline handlers are idiomatic React; option counts and null payloads mirror IPC.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */

// Props carry readonly variant option arrays.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AltVariantControl, ItemControlsMeta, VariantSlot } from "../../../backend/types";
import type { JSX } from "react";

interface VariantControlProps {
  readonly itemId: number;
  readonly controls: ItemControlsMeta;
  readonly disabled: boolean;
  readonly onSetVariant: (itemId: number, variant: number) => Promise<boolean>;
  readonly onSetVariantSlot?:
    | ((itemId: number, slot: VariantSlot, variantId: number) => Promise<boolean>)
    | undefined;
}

function selectedValueOf(selected: number | null): string {
  if (selected === null) {
    return "";
  }
  return String(selected);
}

function altLabelOf(slot: number, grouped: boolean): string {
  if (grouped) {
    return `Variant Group ${slot}`;
  }
  if (slot === 1) {
    return "Alt Variant";
  }
  return `Alt Variant ${slot}`;
}

interface VariantSelectSpec {
  readonly key: string;
  readonly label: string;
  readonly ariaLabel: string;
  readonly selected: number | null;
  readonly options: AltVariantControl["options"];
  readonly disabled: boolean;
  readonly onSelect: (variantId: number) => void;
}

function altSelectorsOf(props: VariantControlProps): readonly VariantSelectSpec[] {
  const { controls, disabled, itemId, onSetVariantSlot } = props;
  return controls.alt_variants
    .filter((alt) => alt.options.length > 0)
    .map((alt) => {
      const label = altLabelOf(alt.slot, controls.uses_variant_groups);
      return {
        ariaLabel: label,
        disabled: disabled || onSetVariantSlot === undefined,
        key: `alt-${alt.slot}`,
        label,
        onSelect: (next) => {
          void onSetVariantSlot?.(itemId, { alt: alt.slot }, next);
        },
        options: alt.options,
        selected: alt.selected,
      };
    });
}

function collectSelectors(props: VariantControlProps): readonly VariantSelectSpec[] {
  const { controls, disabled, itemId, onSetVariant, onSetVariantSlot } = props;
  const rows: VariantSelectSpec[] = [];
  if (!controls.uses_variant_groups && controls.variant_options.length > 0) {
    rows.push({
      ariaLabel: "Primary item variant",
      disabled,
      key: "primary",
      label: "Variant",
      onSelect: (next) => {
        void onSetVariant(itemId, next);
      },
      options: controls.variant_options,
      selected: controls.selected_variant,
    });
  }
  rows.push(...altSelectorsOf(props));
  if (controls.base_variant !== null && controls.base_variant.options.length > 0) {
    rows.push({
      ariaLabel: "Base item variant",
      disabled: disabled || onSetVariantSlot === undefined,
      key: "base",
      label: "Base Variant",
      onSelect: (next) => {
        void onSetVariantSlot?.(itemId, "base", next);
      },
      options: controls.base_variant.options,
      selected: controls.base_variant.selected,
    });
  }
  return rows;
}

/** Primary, alternate (1..5), grouped, and `PoE` 2 base item variant selectors. */
function VariantControl(props: VariantControlProps): JSX.Element | undefined {
  const selectors = collectSelectors(props);
  const showGroupedFallback = props.controls.uses_variant_groups && selectors.length === 0;
  if (selectors.length === 0 && !showGroupedFallback) {
    return undefined;
  }
  return (
    <div className="item-control-section" aria-label="Item variants">
      {showGroupedFallback && (
        <>
          <div className="item-control-title">Variant</div>
          <p className="muted item-control-hint">
            Uses versioned or grouped variants. Edit the raw item text to change version or group
            selections.
          </p>
        </>
      )}
      {selectors.map((spec) => (
        <label key={spec.key} className="item-control-row">
          <span>{spec.label}</span>
          <select
            aria-label={spec.ariaLabel}
            value={selectedValueOf(spec.selected)}
            disabled={spec.disabled}
            onChange={(event) => {
              const next = Math.trunc(Number(event.target.value));
              if (Number.isFinite(next)) {
                spec.onSelect(next);
              }
            }}
          >
            {spec.selected === null && <option value="">—</option>}
            {spec.options.map((opt) => (
              <option key={opt.id} value={String(opt.id)}>
                {opt.label}
              </option>
            ))}
          </select>
        </label>
      ))}
    </div>
  );
}

export { VariantControl };
