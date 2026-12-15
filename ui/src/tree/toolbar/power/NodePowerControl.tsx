// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, PowerMetric } from "../../../backend/types";
import type { DepthChoice } from "./power-depth";
import { DepthSelect } from "./DepthSelect";
import type { JSX } from "react";
import { StatSelect } from "./StatSelect";

/** The node power controls: shown, stat, depth, the report, and the request error. */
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
  readonly error: string;
}

function reportLabel(open: boolean): string {
  if (open) {
    return "Hide Power Report";
  }
  return "Show Power Report";
}

/** The tooltip of "Show Node Power". The heatmap uses the RED/BLUE theme of upstream. */
const SHOW_POWER_HELP =
  "When enabled, an estimate of the offensive and defensive strength of\neach unallocated " +
  "passive is calculated and displayed visually.\nOffensive power shows as red, defensive " +
  "power as blue.";

/**
 * The node power controls of upstream `TreeTab`: "Show Node Power", the depth list, and while
 * node power shows, the stat list and the power report button. A failed request shows its error.
 */
function NodePowerControl({ power }: { readonly power: NodePowerState }): JSX.Element {
  const { shown, error } = power;
  return (
    <div className="node-power" role="group" aria-label="Node power">
      <label title={SHOW_POWER_HELP}>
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
        <>
          <StatSelect
            game={power.game}
            metric={power.metric}
            onMetric={(metric) => {
              power.onMetric(metric);
            }}
          />
          <button
            type="button"
            aria-pressed={power.reportOpen}
            onClick={() => {
              power.onReport(!power.reportOpen);
            }}
          >
            {reportLabel(power.reportOpen)}
          </button>
        </>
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
