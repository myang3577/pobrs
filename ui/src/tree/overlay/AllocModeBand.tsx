// The band style depends on the mode. Memoizing it adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-object-as-prop */

import type { AllocMode } from "../../backend/types";
import type { JSX } from "react";
import { WEAPON_SET_COLORS } from "../draw/weapon-sets";

/** Upstream draws the band in the weapon set color at 40% opacity. */
const BAND_ALPHA = "66";
const MAIN_MODE = 0;

/**
 * The band of upstream `PassiveTreeView:DrawAllocMode` at the bottom of the `PoE` 2 tree while
 * clicks allocate into a weapon set. Main mode has no band.
 */
function AllocModeBand({ allocMode }: { readonly allocMode: AllocMode }): JSX.Element | undefined {
  if (allocMode === MAIN_MODE) {
    return undefined;
  }
  return (
    <div
      className="tree-alloc-mode-band"
      role="status"
      style={{ background: `${WEAPON_SET_COLORS[allocMode].edge}${BAND_ALPHA}` }}
    >
      Allocating Weapon set {allocMode} Mode
    </div>
  );
}

export { AllocModeBand };
