import type { CalcMode } from "../../../backend/types";

/** What the Calcs tab calculates besides the skill. */
interface CalcsOptionValues {
  readonly mode: CalcMode;
  /** Shows the minion of the skill in place of the player. */
  readonly showMinion: boolean;
}

const DEFAULT_OPTIONS: CalcsOptionValues = { mode: "effective", showMinion: false };

export { DEFAULT_OPTIONS };
export type { CalcsOptionValues };
