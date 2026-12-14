// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import {
  ascendancyOutcome,
  isAscendancyOutcome,
  withAscendancyOutcome,
} from "../saved/search-rows";
import type { JSX } from "react";
import type { TimelessModOption } from "../../../../backend/types";
import { useId } from "react";

/** The value of `Any`, which asks for no outcome. */
const ANY = "";

/**
 * `Required ascendancy outcome:` of Reclaimed Malevolence: `Any`, or the ascendancy notable that a
 * seed must give. The choice is a row of the `Desired Nodes` list (`abyssAscendancySelect`).
 */
function AscendancyOutcome({
  mods,
  desired,
  onDesired,
}: {
  readonly mods: readonly TimelessModOption[];
  readonly desired: string;
  readonly onDesired: (text: string) => void;
}): JSX.Element {
  const id = useId();
  const outcomes = mods
    .filter((mod) => isAscendancyOutcome(mod.id))
    .toSorted((first, second) => first.name.localeCompare(second.name));
  const chosen = ascendancyOutcome(desired);
  const value = outcomes.find((mod) => mod.id === chosen)?.id ?? ANY;
  return (
    <div className="timeless-column-group">
      <label htmlFor={id}>Required ascendancy outcome:</label>
      <select
        id={id}
        value={value}
        onChange={(event) => {
          const picked = event.currentTarget.value;
          onDesired(withAscendancyOutcome(desired, outcomes.find((mod) => mod.id === picked)?.id));
        }}
      >
        <option value={ANY}>Any</option>
        {outcomes.map((mod) => (
          <option key={mod.id} value={mod.id} title={mod.stat_lines.join("\n")}>
            {mod.name}
          </option>
        ))}
      </select>
    </div>
  );
}

export { AscendancyOutcome };
