// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { JSX } from "react";
import { POWER_COLORS } from "../draw/node-power";
import type { PowerStat } from "../../backend/types";

/** The heatmap stat, its request state, and the action that selects another stat. */
interface NodePowerState {
  readonly stat: PowerStat | undefined;
  readonly onStat: (stat: PowerStat | undefined) => void;
  readonly loading: boolean;
  readonly error: string;
}

const OFF = "off";

const STAT_OPTIONS: readonly { readonly value: PowerStat; readonly label: string }[] = [
  { label: "DPS", value: "dps" },
  { label: "Life", value: "life" },
  { label: "ES", value: "es" },
  { label: "EHP", value: "ehp" },
];

const LEGEND = [
  { label: "Negative", style: { background: POWER_COLORS.negative } },
  { label: "Zero", style: { background: POWER_COLORS.neutral } },
  { label: "Positive", style: { background: POWER_COLORS.positive } },
] as const;

/** Selects the heatmap stat, and shows its legend and request state. */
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
