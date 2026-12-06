// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { POWER_COLORS } from "../draw/node-power";
import type { PowerMode } from "../draw/node-power";
import type { PowerStat } from "../../backend/types";

/** The heatmap stat, its request state, and the action that selects another stat. */
interface NodePowerState {
  readonly stat: PowerStat | undefined;
  readonly onStat: (stat: PowerStat | undefined) => void;
  readonly loading: boolean;
  readonly error: string;
  /** Whether the rings score the total delta or the delta per passive point. */
  readonly mode: PowerMode;
  readonly onMode: (mode: PowerMode) => void;
  /** Whether the power report drawer is open. */
  readonly reportOpen: boolean;
  readonly onReport: (open: boolean) => void;
}

const OFF = "off";

const STAT_OPTIONS: readonly { readonly value: PowerStat; readonly label: string }[] = [
  { label: "DPS", value: "dps" },
  { label: "Combined DPS", value: "combined_dps" },
  { label: "Full DPS", value: "full_dps" },
  { label: "Life", value: "life" },
  { label: "ES", value: "es" },
  { label: "EHP", value: "ehp" },
];

const LEGEND = [
  { label: "Negative", style: { background: POWER_COLORS.negative } },
  { label: "Zero", style: { background: POWER_COLORS.neutral } },
  { label: "Positive", style: { background: POWER_COLORS.positive } },
] as const;

function modeOf(perPoint: boolean): PowerMode {
  if (perPoint) {
    return "per_point";
  }
  return "total";
}

/**
 * Selects the heatmap stat and its per-point mode, opens the power report, and shows the legend
 * and request state.
 */
function NodePowerControl({ power }: { readonly power: NodePowerState }): JSX.Element {
  const { stat, loading, error } = power;
  return (
    <div className="node-power" role="group" aria-label="Node power">
      <label>
        Power
        <select
          value={stat ?? OFF}
          onChange={(event) => {
            power.onStat(STAT_OPTIONS.find((option) => option.value === event.target.value)?.value);
          }}
        >
          <option value={OFF}>Off</option>
          {STAT_OPTIONS.map((option) => (
            <option key={option.value} value={option.value}>
              {option.label}
            </option>
          ))}
        </select>
      </label>
      {stat !== undefined && (
        <label title="Score each candidate by its delta divided by its path points">
          <input
            type="checkbox"
            checked={power.mode === "per_point"}
            onChange={(event) => {
              power.onMode(modeOf(event.target.checked));
            }}
          />
          Per point
        </label>
      )}
      <button
        type="button"
        aria-pressed={power.reportOpen}
        onClick={() => {
          power.onReport(!power.reportOpen);
        }}
      >
        Power Report
      </button>
      {stat !== undefined && (
        <ul className="power-legend" aria-label="Power legend">
          {LEGEND.map((entry) => (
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
