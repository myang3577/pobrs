// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { DUAL_POWER_COLORS, POWER_COLORS } from "../draw/node-power";
import type { JSX } from "react";
import type { PowerMode } from "../draw/node-power";
import type { PowerStat } from "../../backend/types";

/** Active heatmap selection: a single stat or the dual Offence / Defence channel blend. */
type PowerSelection = PowerStat | "offence_defence";

const DUAL_POWER_SELECTION = "offence_defence" as const;

/** The heatmap stat, its request state, and the action that selects another stat. */
interface NodePowerState {
  readonly stat: PowerSelection | undefined;
  readonly onStat: (stat: PowerSelection | undefined) => void;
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

const STAT_OPTIONS: readonly { readonly value: PowerSelection; readonly label: string }[] = [
  { label: "Offence / Defence", value: DUAL_POWER_SELECTION },
  { label: "DPS", value: "dps" },
  { label: "Combined DPS", value: "combined_dps" },
  { label: "Full DPS", value: "full_dps" },
  { label: "Life", value: "life" },
  { label: "ES", value: "es" },
  { label: "EHP", value: "ehp" },
  { label: "Physical Max Hit", value: "physical_max_hit" },
  { label: "Lightning Max Hit", value: "lightning_max_hit" },
  { label: "Cold Max Hit", value: "cold_max_hit" },
  { label: "Fire Max Hit", value: "fire_max_hit" },
  { label: "Chaos Max Hit", value: "chaos_max_hit" },
];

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
  stat: PowerSelection,
): readonly { readonly label: string; readonly style: { readonly background: string } }[] {
  if (stat === DUAL_POWER_SELECTION) {
    return DUAL_LEGEND;
  }
  return SINGLE_LEGEND;
}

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
          {legendEntries(stat).map((entry) => (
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

export { DUAL_POWER_SELECTION, NodePowerControl };
export type { NodePowerState, PowerSelection };
