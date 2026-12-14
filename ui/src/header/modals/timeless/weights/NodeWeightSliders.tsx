// Inline handlers are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { FinderRow } from "../options/FinderRow";
import type { JSX } from "react";
import type { NodeWeightControls } from "./use-node-weights";
import type { TimelessModOption } from "../../../../backend/types";
import { WeightSlider } from "./WeightSlider";
import { isAscendancyOutcome } from "../saved/search-rows";
import { sliderTitles } from "./slider-titles";

/**
 * The weight sliders and `Search for Node` of upstream's finder. The list of passives starts with
 * `...`; the outcomes of `Required ascendancy outcome:` are not in it.
 */
function NodeWeightSliders({
  controls,
  mods,
}: {
  readonly controls: NodeWeightControls;
  readonly mods: readonly TimelessModOption[];
}): JSX.Element {
  const titles = sliderTitles(controls.selected);
  return (
    <>
      <WeightSlider
        label="Primary Node Weight:"
        title={titles.primary}
        field="primary"
        controls={controls}
      />
      <WeightSlider
        label="Secondary Node Weight:"
        title={titles.secondary}
        field="secondary"
        controls={controls}
        disabled={!controls.secondaryEnabled}
      />
      <WeightSlider
        label="Minimum Node Weight:"
        title="Seeds that do not meet the minimum weight threshold for a desired node are excluded from the search results."
        field="minimum"
        controls={controls}
      />
      <FinderRow label="Search for Node:">
        {(id) => (
          <select
            id={id}
            value={controls.selected?.id ?? ""}
            onChange={(event) => {
              controls.handleSelect(event.currentTarget.value);
            }}
          >
            <option value="">...</option>
            {mods
              .filter((mod) => !isAscendancyOutcome(mod.id))
              .map((mod) => (
                <option key={mod.id} value={mod.id} title={mod.stat_lines.join("\n")}>
                  {mod.name}
                </option>
              ))}
          </select>
        )}
      </FinderRow>
    </>
  );
}

export { NodeWeightSliders };
