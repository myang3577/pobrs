import type { NodePowerEntry, PowerStat } from "../../../backend/types";
import { POWER_STAT_LABELS, formatGain, formatSignedDelta, relativeGain } from "../power-report";
import type { JSX } from "react";
import { powerScore } from "../../draw/node-power";

/** The power heatmap entry of one candidate, with its stat and the build baseline. */
interface NodePowerDetail {
  readonly stat: PowerStat;
  readonly entry: NodePowerEntry;
  readonly baseline: number;
}

/** Total delta, delta per point, and percent gain of a power heatmap candidate. */
function PowerDetails({ power }: { readonly power: NodePowerDetail }): JSX.Element {
  const { entry } = power;
  return (
    <div className="tree-diff">
      <div className="muted">Power ({POWER_STAT_LABELS[power.stat]}):</div>
      <div>Total: {formatSignedDelta(entry.delta)}</div>
      <div>
        Per point: {formatSignedDelta(powerScore(entry, "per_point"))} ({entry.points} pts)
      </div>
      <div>Gain: {formatGain(relativeGain(entry.delta, power.baseline))}</div>
    </div>
  );
}

export { PowerDetails };
export type { NodePowerDetail };
