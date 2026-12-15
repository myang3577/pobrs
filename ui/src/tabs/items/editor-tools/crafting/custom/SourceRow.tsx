// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// DOM events are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { ModifierSource, ModifierSourceId } from "./add-modifier";
import { FilterSelect } from "../../../uniques/FilterSelect";
import type { Game } from "../../../../../backend/types";
import type { JSX } from "react";
import { MOD_SORT_OPTIONS } from "../../../uniques/sort-stats";

const ONE_SOURCE = 1;

interface SourceRowProps {
  readonly game: Game;
  readonly sources: readonly ModifierSource[];
  readonly source: ModifierSourceId | undefined;
  readonly sortStat: string;
  readonly onSource: (source: ModifierSourceId) => void;
  readonly onSort: (stat: string) => void;
}

/** "Source:", and "Sort by:" for a source with a modifier list. */
function SourceRow({
  game,
  sources,
  source,
  sortStat,
  onSource,
  onSort,
}: SourceRowProps): JSX.Element {
  return (
    <div className="craft-row">
      <label className="item-control-row">
        <span>Source:</span>
        <select
          value={source ?? ""}
          disabled={sources.length <= ONE_SOURCE}
          onChange={(event) => {
            const next = sources.find((entry) => entry.id === event.target.value);
            if (next !== undefined) {
              onSource(next.id);
            }
          }}
        >
          {sources.map((entry) => (
            <option key={entry.id} value={entry.id}>
              {entry.label}
            </option>
          ))}
        </select>
      </label>
      {source !== "custom" && (
        <div className="item-control-row">
          <span>Sort by:</span>
          <FilterSelect
            label="Sort by"
            options={MOD_SORT_OPTIONS[game]}
            value={sortStat}
            onChange={onSort}
          />
        </div>
      )}
    </div>
  );
}

export { SourceRow };
