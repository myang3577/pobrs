// React component props include function types.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The filter editor defines a local row and uses inline form handlers.
/* oxlint-disable react/no-multi-comp, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable eslint/no-ternary, eslint/no-magic-numbers */

import type { TimelessModFilter, TimelessModOption } from "../../../backend/types";
import type { JSX } from "react";
import { useState } from "react";

type FinderFilter = Required<TimelessModFilter>;

interface TimelessFiltersProps {
  readonly mods: readonly TimelessModOption[];
  readonly filters: readonly FinderFilter[];
  readonly onChange: (filters: readonly FinderFilter[]) => void;
}

function filterValue(value: number): string {
  return Number.isNaN(value) ? "" : String(value);
}

function parseWeightDraft(raw: string): number {
  const trimmed = raw.trim();
  if (trimmed === "") {
    return Number.NaN;
  }
  return Number(trimmed);
}

function FilterRow({
  mod,
  filter,
  onEdit,
  onRemove,
}: {
  readonly mod: TimelessModOption;
  readonly filter: FinderFilter;
  readonly onEdit: (patch: Partial<FinderFilter>) => void;
  readonly onRemove: () => void;
}): JSX.Element {
  const [weightState, setWeightState] = useState({
    draft: filterValue(filter.weight),
    tracked: filter.weight,
  });
  let weightDraft = weightState.draft;
  if (
    !Object.is(weightState.tracked, filter.weight) &&
    !Object.is(parseWeightDraft(weightDraft), filter.weight)
  ) {
    weightDraft = filterValue(filter.weight);
    setWeightState({ draft: weightDraft, tracked: filter.weight });
  }
  return (
    <li className="timeless-filter">
      <span>{mod.name}</span>
      <label>
        Weight
        <input
          type="text"
          inputMode="decimal"
          aria-label={`Weight for ${mod.name}`}
          value={weightDraft}
          onChange={(event) => {
            const draft = event.currentTarget.value;
            const parsed = parseWeightDraft(draft);
            setWeightState({ draft, tracked: parsed });
            onEdit({ weight: parsed });
          }}
        />
      </label>
      <label>
        Min Count
        <input
          type="number"
          aria-label={`Min Count for ${mod.name}`}
          min="0"
          step="1"
          value={filterValue(filter.min_count)}
          onChange={(event) => {
            onEdit({ min_count: event.currentTarget.valueAsNumber });
          }}
        />
      </label>
      <button type="button" aria-label={`Remove ${mod.name}`} onClick={onRemove}>
        Remove
      </button>
    </li>
  );
}

function TimelessFilters({ filters, mods, onChange }: TimelessFiltersProps): JSX.Element {
  const [query, setQuery] = useState("");
  const term = query.trim().toLowerCase();
  const available = mods.filter(
    (mod) =>
      !filters.some((filter) => filter.mod_id === mod.id) &&
      [mod.name, ...mod.stat_lines].some((line) => line.toLowerCase().includes(term)),
  );
  function addFilter(mod_id: string): void {
    if (filters.some((filter) => filter.mod_id === mod_id)) {
      return;
    }
    onChange([...filters, { min_count: 1, mod_id, weight: 1 }]);
  }
  function editFilter(id: string, patch: Partial<FinderFilter>): void {
    onChange(filters.map((filter) => (filter.mod_id === id ? { ...filter, ...patch } : filter)));
  }
  return (
    <div className="timeless-filters">
      <label>
        Desired Stats / Notables
        <input
          type="search"
          value={query}
          onChange={(event) => {
            setQuery(event.currentTarget.value);
          }}
        />
      </label>
      {available.length > 0 && (
        <ul className="timeless-mods" aria-label="Available mods">
          {available.map((mod) => (
            <li key={mod.id}>
              <button
                type="button"
                onClick={() => {
                  addFilter(mod.id);
                }}
              >
                {mod.name}
                {mod.stat_lines.length > 0 && ` · ${mod.stat_lines.join(" · ")}`}
              </button>
            </li>
          ))}
        </ul>
      )}
      {term !== "" && available.length === 0 && <p className="muted">No matching mods to add.</p>}
      {filters.length > 0 && (
        <ul aria-label="Active filters">
          {filters.flatMap((filter) => {
            const mod = mods.find((entry) => entry.id === filter.mod_id);
            if (mod === undefined) {
              return [];
            }
            return [
              <FilterRow
                key={mod.id}
                mod={mod}
                filter={filter}
                onEdit={(patch) => {
                  editFilter(mod.id, patch);
                }}
                onRemove={() => {
                  onChange(filters.filter((entry) => entry.mod_id !== mod.id));
                }}
              />,
            ];
          })}
        </ul>
      )}
    </div>
  );
}

export { TimelessFilters };
export type { FinderFilter };
