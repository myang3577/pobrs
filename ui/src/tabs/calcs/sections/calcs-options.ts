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

export { CALC_MODES, DEFAULT_OPTIONS };
export type { CalcsOptionValues };
