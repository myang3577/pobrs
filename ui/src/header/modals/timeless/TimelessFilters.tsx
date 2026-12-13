// React component props include function types.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// The filter editor defines a local row and uses inline form handlers.
/* oxlint-disable react/no-multi-comp, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable eslint/no-ternary, eslint/no-magic-numbers */

import type { FinderFilter, MinimumWeight } from "./saved/search-list";
import type { JSX } from "react";
import { REQUIRED } from "./saved/search-list";
import type { TimelessModOption } from "../../../backend/types";
import { rollsStats } from "./fallback/use-timeless-fallback";
import { useState } from "react";

interface TimelessFiltersProps {
  /** The jewel type. A jewel that rolls its stats gives each filter a second weight. */
  readonly jewelType: number;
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

function minimumText(value: MinimumWeight): string {
  if (value === REQUIRED) {
    return "Required";
  }
  return Number.isNaN(value) ? "" : String(value);
}

/** A number, `Required` in any case, or `NaN` for an empty or other text. */
function parseMinimum(text: string): MinimumWeight {
  const trimmed = text.trim();
  if (trimmed.toLowerCase() === REQUIRED) {
    return REQUIRED;
  }
  return trimmed === "" ? Number.NaN : Number(trimmed);
}

/**
 * The `Minimum Node Weight` of a row: seeds whose matches of the passive score less are left out.
 * `Required` keeps the seeds with a match of any positive score, as upstream's slider at its end.
 */
function MinimumWeightInput({
  label,
  value,
  onChange,
}: {
  readonly label: string;
  readonly value: MinimumWeight;
  readonly onChange: (value: MinimumWeight) => void;
}): JSX.Element {
  const [draft, setDraft] = useState({ text: minimumText(value), value });
  let { text } = draft;
  // A change from outside the input, such as generated weights, shows the new value.
  if (!Object.is(draft.value, value) && !Object.is(parseMinimum(text), value)) {
    text = minimumText(value);
    setDraft({ text, value });
  }
  return (
    <label>
      Minimum Node Weight
      <input
        type="text"
        inputMode="decimal"
        aria-label={label}
        title="Seeds that do not meet the minimum weight threshold for a desired node are excluded from the search results."
        value={text}
        onChange={(event) => {
          const next = event.currentTarget.value;
          const parsed = parseMinimum(next);
          setDraft({ text: next, value: parsed });
          onChange(parsed);
        }}
      />
    </label>
  );
}

function FilterRow({
  mod,
  filter,
  rolls,
  onEdit,
  onRemove,
}: {
  readonly mod: TimelessModOption;
  readonly filter: FinderFilter;
  readonly rolls: boolean;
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
      {rolls && (
        <label>
          Second Weight
          <input
            type="number"
            step="any"
            min="0"
            aria-label={`Second weight for ${mod.name}`}
            value={filterValue(filter.second_weight)}
            onChange={(event) => {
              onEdit({ second_weight: event.currentTarget.valueAsNumber });
            }}
          />
        </label>
      )}
      <MinimumWeightInput
        label={`Minimum Node Weight for ${mod.name}`}
        value={filter.min_weight}
        onChange={(min_weight) => {
          onEdit({ min_weight });
        }}
      />
      <button type="button" aria-label={`Remove ${mod.name}`} onClick={onRemove}>
        Remove
      </button>
    </li>
  );
}

function TimelessFilters({
  filters,
  jewelType,
  mods,
  onChange,
}: TimelessFiltersProps): JSX.Element {
  const rolls = rollsStats(jewelType);
  const [query, setQuery] = useState("");
  const term = query.trim().toLowerCase();
  const available = mods.filter(
    (mod) =>
      !filters.some((filter) => filter.mod_id === mod.id) &&
      [mod.name, ...mod.stat_lines].some((line) => line.toLowerCase().includes(term)),
  );
  /** Upstream's sliders start at 1, 1, and 0. The second is 0 for a passive with one stat. */
  function addFilter(mod: TimelessModOption): void {
    if (filters.some((filter) => filter.mod_id === mod.id)) {
      return;
    }
    const second_weight = rolls && mod.stat_lines.length > 1 ? 1 : 0;
    onChange([...filters, { min_weight: 0, mod_id: mod.id, second_weight, weight: 1 }]);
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
                  addFilter(mod);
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
                rolls={rolls}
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

export { MinimumWeightInput, TimelessFilters };
