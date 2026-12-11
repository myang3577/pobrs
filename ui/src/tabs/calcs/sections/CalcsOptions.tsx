// Inline handlers are idiomatic React; memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props and callback signatures are readonly at the interface level.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { CalcMode } from "../../../backend/types";
import type { CalcsOptionValues } from "./calcs-options";
import type { JSX } from "react";

interface CalcsOptionsProps {
  readonly values: CalcsOptionValues;
  /** Whether the skill has a minion to show. */
  readonly hasMinion: boolean;
  readonly onChange: (values: CalcsOptionValues) => void;
}

const MODES: readonly { readonly mode: CalcMode; readonly label: string }[] = [
  { label: "Unbuffed", mode: "unbuffed" },
  { label: "Buffed", mode: "buffed" },
  { label: "In Combat", mode: "combat" },
  { label: "Effective DPS", mode: "effective" },
];

const MODE_HELP = `Unbuffed: no auras, buffs, or other effects. This is your character in town.
Buffed: auras and buffs apply.
In Combat: charges and combat buffs also apply.
Effective DPS: curses and the properties of the enemy also apply.
The sidebar always shows Effective DPS.`;

/** The calculation mode of the Calcs tab, and the choice of the actor that it shows. */
function CalcsOptions({ values, hasMinion, onChange }: CalcsOptionsProps): JSX.Element {
  return (
    <>
      <label title={MODE_HELP}>
        Calculation mode{" "}
        <select
          aria-label="Calculation mode"
          value={values.mode}
          onChange={(event) => {
            const next = MODES.find(({ mode }) => mode === event.target.value);
            if (next !== undefined) {
              onChange({ ...values, mode: next.mode });
            }
          }}
        >
          {MODES.map(({ label, mode }) => (
            <option key={mode} value={mode}>
              {label}
            </option>
          ))}
        </select>
      </label>
      {hasMinion && (
        <label className="check">
          <input
            type="checkbox"
            checked={values.showMinion}
            onChange={(event) => {
              onChange({ ...values, showMinion: event.target.checked });
            }}
          />
          <span>Show minion stats</span>
        </label>
      )}
    </>
  );
}

export { CalcsOptions };
