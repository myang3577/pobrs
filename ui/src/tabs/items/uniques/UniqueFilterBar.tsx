// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly arrays and DOM event handlers.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FilterOption, UniqueFilters } from "./unique-filters";
import { REQUIREMENTS, SEARCH_MODES, SOURCES } from "./unique-filters";
import { FilterSelect } from "./FilterSelect";
import type { Game } from "../../../backend/types";
import type { JSX } from "react";
import { SORT_OPTIONS } from "./sort-stats";
import { TypeSelect } from "../TypeSelect";
import { useEquipmentSlots } from "../doll/slots/equipment-slots";

interface UniqueFilterBarProps {
  readonly game: Game;
  /** `Unique` or `Rare`, which starts the accessible names. */
  readonly noun: "Rare" | "Unique";
  readonly filters: UniqueFilters;
  readonly itemTypes: readonly string[];
  readonly leagues: readonly string[];
  /** The stat that sorts the items. An empty text sorts them by name. */
  readonly sortStat: string;
  readonly onFiltersChange: (filters: UniqueFilters) => void;
  readonly onSortStatChange: (stat: string) => void;
}

const ANY_LEAGUE = [{ label: "Any league", value: "" }];
const JEWEL_SLOT = [{ label: "Jewel", value: "Jewel" }];
const AUTO_SLOT = [{ label: "Target slot: Auto", value: "" }];

function namedOptions(
  first: readonly FilterOption<string>[],
  values: readonly string[],
  last: readonly FilterOption<string>[] = [],
): readonly FilterOption<string>[] {
  return [...first, ...values.map((value) => ({ label: value, value })), ...last];
}

/** Search, filter, and sort controls of the item database. Rare templates have fewer filters. */
function UniqueFilterBar({
  game,
  noun,
  filters,
  itemTypes,
  leagues,
  sortStat,
  onFiltersChange,
  onSortStatChange,
}: UniqueFilterBarProps): JSX.Element {
  const slots = useEquipmentSlots(game);
  function change(next: Partial<UniqueFilters>): void {
    onFiltersChange({ ...filters, ...next });
  }
  return (
    <>
      <div className="form-row">
        <input
          type="search"
          aria-label={`Search ${noun.toLowerCase()} items`}
          placeholder="Search name, base, or modifiers..."
          value={filters.query}
          onChange={(event) => {
            change({ query: event.target.value });
          }}
        />
        <FilterSelect
          label={`${noun} search mode`}
          options={SEARCH_MODES}
          value={filters.searchMode}
          onChange={(searchMode) => {
            change({ searchMode });
          }}
        />
        <TypeSelect
          label={`${noun} item type`}
          types={itemTypes}
          value={filters.itemType}
          onChange={(itemType) => {
            change({ itemType });
          }}
        />
        <FilterSelect
          label={`${noun} target slot`}
          options={namedOptions(AUTO_SLOT, slots, JEWEL_SLOT)}
          value={filters.targetSlot}
          onChange={(targetSlot) => {
            change({ targetSlot });
          }}
        />
      </div>
      <div className="form-row">
        <FilterSelect
          label={`${noun} sort stat`}
          options={SORT_OPTIONS[game]}
          value={sortStat}
          onChange={onSortStatChange}
        />
        {noun === "Unique" && (
          <>
            <FilterSelect
              label="Unique league"
              options={namedOptions(ANY_LEAGUE, leagues)}
              value={filters.league}
              onChange={(league) => {
                change({ league });
              }}
            />
            <FilterSelect
              label="Unique requirements"
              options={REQUIREMENTS}
              value={filters.requirement}
              onChange={(requirement) => {
                change({ requirement });
              }}
            />
            <FilterSelect
              label="Unique source"
              options={SOURCES}
              value={filters.source}
              onChange={(source) => {
                change({ source });
              }}
            />
          </>
        )}
      </div>
    </>
  );
}

export { UniqueFilterBar };
