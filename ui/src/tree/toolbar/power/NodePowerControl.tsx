// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { DUAL_POWER_COLORS, POWER_COLORS } from "../../draw/node-power";
import type { Game, PowerMetric } from "../../../backend/types";
import type { DepthChoice } from "./power-depth";
import { DepthSelect } from "./DepthSelect";
import type { JSX } from "react";
import { StatSelect } from "./StatSelect";

/** The node power controls: shown, stat, depth, the report, and the request state. */
interface NodePowerState {
  readonly game: Game;
  /** Whether the heatmap shows ("Show Node Power"). */
  readonly shown: boolean;
  readonly onShown: (shown: boolean) => void;
  readonly metric: PowerMetric;
  readonly onMetric: (metric: PowerMetric) => void;
  readonly depth: DepthChoice;
  readonly onDepth: (depth: DepthChoice) => void;
  /** Whether the power report drawer is open. */
  readonly reportOpen: boolean;
  readonly onReport: (open: boolean) => void;
  readonly loading: boolean;
  readonly error: string;
}

const SINGLE_LEGEND = [
  { label: "Negative", style: { background: POWER_COLORS.negative } },
  { label: "Zero", style: { background: POWER_COLORS.neutral } },
  { label: "Positive", style: { background: POWER_COLORS.positive } },
] as const;

const DUAL_LEGEND = [
  { label: "Offence", style: { background: DUAL_POWER_COLORS.offence } },
  { label: "Both", style: { background: DUAL_POWER_COLORS.both } },
  { label: "Defence", style: { background: DUAL_POWER_COLORS.defence } },
] as const;

function legendEntries(
  metric: PowerMetric,
): readonly { readonly label: string; readonly style: { readonly background: string } }[] {
  if (metric.kind === "offence_defence") {
    return DUAL_LEGEND;
  }
  return SINGLE_LEGEND;
}

function reportLabel(open: boolean): string {
  if (open) {
    return "Hide Power Report";
  }
  return "Show Power Report";
}

/**
 * The node power controls of upstream: "Show Node Power", the depth list, the stat list, and
 * the power report button, with the legend and the request state.
 */
function NodePowerControl({ power }: { readonly power: NodePowerState }): JSX.Element {
  const { shown, loading, error } = power;
  return (
    <div className="node-power" role="group" aria-label="Node power">
      <label title="When enabled, an estimate of the offensive and defensive strength of each unallocated passive is calculated and displayed visually.">
        Show Node Power:
        <input
          type="checkbox"
          checked={shown}
          onChange={(event) => {
            power.onShown(event.target.checked);
          }}
        />
      </label>
      <DepthSelect
        depth={power.depth}
        onDepth={(depth) => {
          power.onDepth(depth);
        }}
      />
      {shown && (
        <StatSelect
          game={power.game}
          metric={power.metric}
          onMetric={(metric) => {
            power.onMetric(metric);
          }}
        />
      )}
      <button
        type="button"
        aria-pressed={power.reportOpen}
        onClick={() => {
          power.onReport(!power.reportOpen);
        }}
      >
        {reportLabel(power.reportOpen)}
      </button>
      {shown && (
        <ul className="power-legend" aria-label="Power legend">
          {legendEntries(power.metric).map((entry) => (
            <li key={entry.label}>
              <span className="power-swatch" style={entry.style} />
              {entry.label}
            </li>
          ))}
        </ul>
      )}
      {loading && (
        <span role="status" className="muted">
          Calculating power…
        </span>
      )}
      {error !== "" && (
        <span role="alert" className="error">
          Power failed: {error}
        </span>
      )}
    </div>
  );
}

export { NodePowerControl };
export type { NodePowerState };
