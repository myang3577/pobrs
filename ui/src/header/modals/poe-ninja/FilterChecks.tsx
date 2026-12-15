// Inline handlers and props are idiomatic React. Memoizing each one adds code, not speed.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

import { FILTER_GROUPS, groupNames, toggleFilter } from "./filter-groups";
import type { JSX } from "react";
import type { SimilarBuildFilters } from "../../../shared/poe-ninja/similar-filters";

interface FilterChecksProps {
  readonly filters: SimilarBuildFilters;
  readonly selection: SimilarBuildFilters;
  readonly onChange: (selection: SimilarBuildFilters) => void;
}

const NO_NAMES = 0;

/** A checkbox for each candidate filter of the build. Groups without a candidate do not show. */
function FilterChecks({ filters, selection, onChange }: FilterChecksProps): JSX.Element {
  const shown = FILTER_GROUPS.filter(({ key }) => groupNames(filters, key).length > NO_NAMES);
  return (
    <div className="poe-ninja-filters">
      {shown.map(({ key, title }) => {
        const names = groupNames(filters, key);
        const selected = new Set(groupNames(selection, key));
        return (
          <fieldset key={key}>
            <legend>{title}</legend>
            {names.map((name) => (
              <label key={name} className="check">
                <input
                  type="checkbox"
                  checked={selected.has(name)}
                  onChange={() => {
                    onChange(
                      toggleFilter(filters, selection, { checked: !selected.has(name), key, name }),
                    );
                  }}
                />
                {name}
              </label>
            ))}
          </fieldset>
        );
      })}
    </div>
  );
}

export { FilterChecks };
