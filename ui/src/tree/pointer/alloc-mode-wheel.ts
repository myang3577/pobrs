// Allocation modes are numbered 0 (Main), 1, 2, and 3, as in the build file, and a wheel step is
// One mode up or down.
/* oxlint-disable eslint/no-magic-numbers */

import type { AllocMode } from "../../backend/types";

/** A wheel step: up is `1`, down is `-1`. */
type WheelStep = -1 | 1;

const MODES: readonly AllocMode[] = [0, 1, 2, 3];

/**
 * The allocation mode after an Alt+wheel step over the `PoE` 2 tree, like upstream
 * `PassiveTreeView`: up moves to the next weapon set up to the last one, down moves back to main.
 */
function stepAllocMode(mode: AllocMode, step: WheelStep, weaponSetCount: number): AllocMode {
  const next = Math.max(0, Math.min(weaponSetCount, mode + step));
  return MODES.find((each) => each === next) ?? mode;
}

export { stepAllocMode };
export type { WheelStep };
