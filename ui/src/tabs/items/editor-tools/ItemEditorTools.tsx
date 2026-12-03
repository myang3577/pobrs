// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import {
  appendItemMod,
  isItemCorrupted,
  itemQuality,
  setItemQuality,
  toggleItemCorrupted,
} from "./item-text-helpers";
import type { JSX } from "react";

const MAX_QUALITY = 30;
const FULL_QUALITY = 20;

const QUICK_MODS: readonly string[] = [
  "+80 to maximum Life",
  "+40% to Fire Resistance",
  "+40% to Cold Resistance",
  "+40% to Lightning Resistance",
  "+30% to Chaos Resistance",
  "+50 to maximum Energy Shield",
  "30% increased Movement Speed",
  "15% increased Attack Speed",
  "20% increased Cast Speed",
];

interface ItemEditorToolsProps {
  /** The item text that the tools change. */
  readonly text: string;
  readonly disabled: boolean;
  readonly onChange: (text: string) => void;
}

function clampQuality(value: number): number {
  if (!Number.isFinite(value)) {
    return 0;
  }
  return Math.min(MAX_QUALITY, Math.max(0, Math.trunc(value)));
}

/** Quality, Corrupted, and quick mod controls that edit the header and mod lines of item text. */
function ItemEditorTools({ text, disabled, onChange }: ItemEditorToolsProps): JSX.Element {
  return (
    <div className="form-row item-editor-tools" role="group" aria-label="Item tools">
      <label>
        Quality
        <input
          type="number"
          aria-label="Item quality"
          min={0}
          max={MAX_QUALITY}
          value={itemQuality(text)}
          disabled={disabled}
          onChange={(event) => {
            onChange(setItemQuality(text, clampQuality(event.target.valueAsNumber)));
          }}
        />
      </label>
      <button
        type="button"
        disabled={disabled}
        onClick={() => {
          onChange(setItemQuality(text, FULL_QUALITY));
        }}
      >
        +{FULL_QUALITY}%
      </button>
      <label>
        <input
          type="checkbox"
          checked={isItemCorrupted(text)}
          disabled={disabled}
          onChange={() => {
            onChange(toggleItemCorrupted(text));
          }}
        />
        Corrupted
      </label>
      <select
        aria-label="Quick mod"
        value=""
        disabled={disabled}
        onChange={(event) => {
          onChange(appendItemMod(text, event.target.value));
        }}
      >
        <option value="">Add mod...</option>
        {QUICK_MODS.map((mod) => (
          <option key={mod} value={mod}>
            {mod}
          </option>
        ))}
      </select>
    </div>
  );
}

export { ItemEditorTools };
