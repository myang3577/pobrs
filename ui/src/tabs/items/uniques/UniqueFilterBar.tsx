// Inline handlers are idiomatic React.
/* oxlint-disable react-perf/jsx-no-new-function-as-prop */

// Props carry readonly arrays and DOM refs.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { FilterOption, UniqueFilters } from "./unique-filters";
import type { JSX, RefObject } from "react";
import { REQUIREMENTS, SEARCH_MODES, slotFiltersForGame, sourcesForGame } from "./unique-filters";
import { FilterSelect } from "./FilterSelect";
import type { Game } from "../../../backend/types";
import { SORT_OPTIONS } from "./sort-stats";
import { TypeSelect } from "../TypeSelect";

type DatabaseKind = "Rare" | "Unique" | "Viscera";

interface UniqueFilterBarProps {
  readonly game: Game;
  /** `Unique`, `Rare`, or `Viscera`, which starts the accessible names. */
  readonly noun: DatabaseKind;
  readonly filters: UniqueFilters;
  readonly itemTypes: readonly string[];
  readonly leagues: readonly string[];
  /** The stat that sorts unique items. An empty text sorts them by name. */
  readonly sortStat: string;
  readonly searchInputRef?: RefObject<HTMLInputElement | null> | undefined;
  readonly onFiltersChange: (filters: UniqueFilters) => void;
  readonly onSortStatChange: (stat: string) => void;
}

const ANY_LEAGUE = [{ label: "Any league", value: "" }];
const ANY_SLOT = [{ label: "Any slot", value: "" }];

function namedOptions(
  first: readonly FilterOption<string>[],
  values: readonly string[],
): readonly FilterOption<string>[] {
  return [...first, ...values.map((value) => ({ label: value, value }))];
}

/**
 * Filter rows matching upstream `ItemDBControl.lua:48-73`:
 * - Uniques: [Slot | Type], [Sort | League], [Requirement | Obtainable], [Search | Mode]
 * - Rare Templates & Viscera: [Slot | Type], [Search | Mode]
 */
function UniqueFilterBar({
  game,
  noun,
  filters,
  itemTypes,
  leagues,
  sortStat,
  searchInputRef,
  onFiltersChange,
  onSortStatChange,
}: UniqueFilterBarProps): JSX.Element {
  function change(next: Partial<UniqueFilters>): void {
    onFiltersChange({ ...filters, ...next });
  }
  return (
    <div className="item-db-filters">
      <div className="item-db-row">
        <FilterSelect
          label={`${noun} slot`}
          options={namedOptions(ANY_SLOT, slotFiltersForGame(game))}
          value={filters.slot}
          onChange={(slot) => {
            change({ slot });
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
      </div>
      {noun === "Unique" && (
        <>
          <div className="item-db-row">
            <FilterSelect
              label="Unique sort stat"
              options={SORT_OPTIONS[game]}
              value={sortStat}
              onChange={onSortStatChange}
            />
            <FilterSelect
              label="Unique league"
              options={namedOptions(ANY_LEAGUE, leagues)}
              value={filters.league}
              onChange={(league) => {
                change({ league });
              }}
            />
          </div>
          <div className="item-db-row">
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
              options={sourcesForGame(game)}
              value={filters.source}
              onChange={(source) => {
                change({ source });
              }}
            />
          </div>
        </>
      )}
      <div className="item-db-search-row">
        <input
          ref={searchInputRef}
          type="search"
          aria-label={`Search ${noun.toLowerCase()} items`}
          placeholder="Search"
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
      </div>
    </div>
  );
}

export { UniqueFilterBar };
export type { DatabaseKind };
