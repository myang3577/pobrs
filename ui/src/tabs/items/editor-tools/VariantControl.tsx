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

interface SlotSelector {
  readonly slot: "base" | "version";
  readonly label: string;
  readonly ariaLabel: string;
  readonly control: AltVariantControl | null;
}

function slotSelectorOf(
  props: VariantControlProps,
  { ariaLabel, control, label, slot }: SlotSelector,
): readonly VariantSelectSpec[] {
  if (control === null || control.options.length === 0) {
    return [];
  }
  const { disabled, itemId, onSetVariantSlot } = props;
  return [
    {
      ariaLabel,
      disabled: disabled || onSetVariantSlot === undefined,
      key: slot,
      label,
      onSelect: (next) => {
        void onSetVariantSlot?.(itemId, slot, next);
      },
      options: control.options,
      selected: control.selected,
    },
  ];
}

function primarySelectorOf(props: VariantControlProps): readonly VariantSelectSpec[] {
  const { controls, disabled, itemId, onSetVariant } = props;
  if (controls.uses_variant_groups || controls.variant_options.length === 0) {
    return [];
  }
  return [
    {
      ariaLabel: "Primary item variant",
      disabled,
      key: "primary",
      label: "Variant",
      onSelect: (next) => {
        void onSetVariant(itemId, next);
      },
      options: controls.variant_options,
      selected: controls.selected_variant,
    },
  ];
}

function collectSelectors(props: VariantControlProps): readonly VariantSelectSpec[] {
  const { base_variant: base, version } = props.controls;
  return [
    ...slotSelectorOf(props, {
      ariaLabel: "Item version",
      control: version,
      label: "Version",
      slot: "version",
    }),
    ...primarySelectorOf(props),
    ...altSelectorsOf(props),
    ...slotSelectorOf(props, {
      ariaLabel: "Base item variant",
      control: base,
      label: "Base Variant",
      slot: "base",
    }),
  ];
}

/** Version, primary, alternate (1..5), grouped, and `PoE` 2 base item variant selectors. */
function VariantControl(props: VariantControlProps): JSX.Element | undefined {
  const selectors = collectSelectors(props);
  if (selectors.length === 0) {
    return undefined;
  }
  return (
    <div className="item-control-section" aria-label="Item variants">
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
