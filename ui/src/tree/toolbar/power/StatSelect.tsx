// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, PowerMetric } from "../../../backend/types";
import { POWER_STAT_OPTIONS, metricKey } from "./power-stats";
import type { JSX } from "react";

/** The node power stat list (`treeHeatMapStatSelect`). */
function StatSelect({
  game,
  metric,
  onMetric,
}: {
  readonly game: Game;
  readonly metric: PowerMetric;
  readonly onMetric: (metric: PowerMetric) => void;
}): JSX.Element {
  const options = POWER_STAT_OPTIONS[game];
  return (
    <select
      aria-label="Node power stat"
      value={metricKey(metric)}
      onChange={(event) => {
        const option = options.find((each) => metricKey(each.metric) === event.target.value);
        if (option !== undefined) {
          onMetric(option.metric);
        }
      }}
    >
      {options.map((option) => (
        <option key={metricKey(option.metric)} value={metricKey(option.metric)}>
          {option.label}
        </option>
      ))}
    </select>
  );
}

export { StatSelect };
