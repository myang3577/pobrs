import type { CalcMode } from "../../../backend/types";

/** What the Calcs tab calculates besides the skill. */
interface CalcsOptionValues {
  readonly mode: CalcMode;
  /** Shows the minion of the skill in place of the player. */
  readonly showMinion: boolean;
}

const DEFAULT_OPTIONS: CalcsOptionValues = { mode: "effective", showMinion: false };

const CALC_MODES: readonly { readonly mode: CalcMode; readonly label: string }[] = [
  { label: "Unbuffed", mode: "unbuffed" },
  { label: "Buffed", mode: "buffed" },
  { label: "In Combat", mode: "combat" },
  { label: "Effective DPS", mode: "effective" },
];

/** The entries of the drop-down of the modes. */
const CALC_MODE_OPTIONS: readonly { readonly value: string; readonly label: string }[] =
  CALC_MODES.map(({ label, mode }) => ({ label, value: mode }));

/** The mode whose value is `value`. `undefined` for no mode. */
function calcModeOf(value: string): CalcMode | undefined {
  return CALC_MODES.find(({ mode }) => mode === value)?.mode;
}

export { CALC_MODE_OPTIONS, DEFAULT_OPTIONS, calcModeOf };
export type { CalcsOptionValues };
