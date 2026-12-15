// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FoulbornMod, ItemCraftPatch, ItemRollableMod } from "../../../backend/types";
import type { JSX } from "react";
import { ModRangeSlider } from "./ModRangeSlider";
import { useState } from "react";

const NONE = 0;
const FIRST = 0;
const NOT_FOUND = -1;
const ONE = 1;

/** A line of the drop-down: a modifier with a roll, a Foulborn form, or both. */
interface RangeLine {
  readonly label: string;
  readonly roll: ItemRollableMod | undefined;
  readonly foulborn: { readonly index: number; readonly mod: FoulbornMod } | undefined;
}

/** The text of a Foulborn modifier as the item has it now. */
function foulbornText(mod: FoulbornMod): string {
  if (mod.active) {
    return mod.mutated;
  }
  return mod.original;
}

/**
 * The lines of upstream `rangeLineList`: each modifier with a roll, and each modifier with a
 * Foulborn form. A Foulborn modifier with a roll is one line.
 */
function rangeLines(
  rolls: readonly ItemRollableMod[],
  foulborn: readonly FoulbornMod[],
): readonly RangeLine[] {
  const lines: RangeLine[] = rolls.map((roll) => ({
    foulborn: undefined,
    label: roll.text,
    roll,
  }));
  for (const [index, mod] of foulborn.entries()) {
    const label = foulbornText(mod);
    const position = lines.findIndex((line) => line.foulborn === undefined && line.label === label);
    const line: RangeLine = { foulborn: { index, mod }, label, roll: lines[position]?.roll };
    if (position === NOT_FOUND) {
      lines.push(line);
    } else {
      lines[position] = line;
    }
  }
  return lines;
}

interface ModRangeControlsProps {
  readonly itemId: number;
  readonly mods: readonly ItemRollableMod[];
  readonly foulborn: readonly FoulbornMod[];
  readonly disabled: boolean;
  readonly onSetModRange: (itemId: number, lineId: number, value: number) => Promise<boolean>;
  readonly onPatch: (patch: ItemCraftPatch) => Promise<boolean>;
}

/**
 * The modifier range section of upstream `ItemsTab`: a drop-down of the modifier lines, the
 * Foulborn check box of the chosen line, and its roll slider.
 */
function ModRangeControls({
  itemId,
  mods,
  foulborn,
  disabled,
  onSetModRange,
  onPatch,
}: ModRangeControlsProps): JSX.Element | undefined {
  const [chosen, setChosen] = useState(FIRST);
  const lines = rangeLines(mods, foulborn);
  if (lines.length === NONE) {
    return undefined;
  }
  const index = Math.min(chosen, lines.length - ONE);
  const line = lines[index];
  return (
    <div className="craft-row" role="group" aria-label="Modifier range">
      <select
        aria-label="Modifier line"
        value={index}
        onChange={(event) => {
          setChosen(Number(event.target.value));
        }}
      >
        {lines.map((entry, position) => (
          <option key={`${String(position)}:${entry.label}`} value={position}>
            {entry.label}
          </option>
        ))}
      </select>
      {line?.foulborn !== undefined && (
        <label className="craft-checkbox" title="Foulborn">
          Foulborn
          <input
            type="checkbox"
            checked={line.foulborn.mod.active}
            disabled={disabled}
            onChange={() => {
              const { index: foulbornIndex, mod } = line.foulborn ?? {};
              if (foulbornIndex !== undefined && mod !== undefined) {
                void onPatch({ foulborn: { active: !mod.active, index: foulbornIndex } });
              }
            }}
          />
        </label>
      )}
      {line?.roll !== undefined && (
        <ModRangeSlider
          key={line.roll.line_id}
          itemId={itemId}
          mod={line.roll}
          disabled={disabled}
          onCommit={onSetModRange}
        />
      )}
    </div>
  );
}

export { ModRangeControls };
