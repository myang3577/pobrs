// Inline handlers are idiomatic React; option slices read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable unicorn/no-null */

// Props carry readonly tree notable arrays and ranking entries.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AnointRankEntry, PowerStat } from "../../../../backend/types";
import { MAX_ANOINT_RESULTS, useAnointRanking } from "./anoint/use-anoint-ranking";
import { useMemo, useState } from "react";
import type { AnointOption } from "./tree-notables";
import { AnointRankControls } from "./anoint/AnointRankControls";
import type { JSX } from "react";
import { ManualAnointList } from "./anoint/ManualAnointList";
import type { RankAnointsFn } from "./anoint/use-anoint-ranking";
import { RankedAnointList } from "./anoint/RankedAnointList";

const NO_RANKED_ENTRIES: readonly AnointRankEntry[] = [];

interface AnointPickerProps {
  readonly anoint: string | null;
  readonly notables: readonly AnointOption[];
  readonly buildRevision?: number | undefined;
  readonly rankAnoints?: RankAnointsFn | undefined;
  readonly disabled: boolean;
  readonly onChange: (notable: string | null) => Promise<boolean>;
}

function matchesManualQuery(node: AnointOption, needle: string): boolean {
  return (
    node.name.toLowerCase().includes(needle) ||
    node.stats.some((stat) => stat.toLowerCase().includes(needle)) ||
    (node.recipe?.some((oil) => oil.toLowerCase().includes(needle)) ?? false)
  );
}

function filterManualNotables(
  notables: readonly AnointOption[],
  query: string,
): readonly AnointOption[] {
  const needle = query.trim().toLowerCase();
  if (needle === "") {
    return [];
  }
  return notables.filter((node) => matchesManualQuery(node, needle)).slice(0, MAX_ANOINT_RESULTS);
}

function hasNoMatchingNotables(options: {
  readonly rankEnabled: boolean;
  readonly loading: boolean;
  readonly error: string;
  readonly rankedCount: number;
  readonly query: string;
  readonly manualCount: number;
}): boolean {
  if (options.rankEnabled) {
    return !options.loading && options.error === "" && options.rankedCount === 0;
  }
  return options.query.trim() !== "" && options.manualCount === 0;
}

/** Searchable notable picker for item Anoint / Instill (`Allocates <Notable>`). */
function AnointPicker({
  anoint,
  notables,
  buildRevision = 0,
  rankAnoints,
  disabled,
  onChange,
}: AnointPickerProps): JSX.Element {
  const [query, setQuery] = useState("");
  const [rankEnabled, setRankEnabled] = useState(false);
  const [stat, setStat] = useState<PowerStat>("combined_dps");
  const ranking = useAnointRanking(rankAnoints, {
    buildRevision,
    enabled: rankEnabled,
    query,
    stat,
  });
  const matches = useMemo(() => filterManualNotables(notables, query), [notables, query]);

  async function selectNotable(name: string): Promise<void> {
    if (await onChange(name)) {
      setQuery("");
    }
  }

  const canBrowse = notables.length > 0 || rankAnoints !== undefined;
  const rankedEntries = ranking.result?.entries ?? NO_RANKED_ENTRIES;
  const showNoMatches = hasNoMatchingNotables({
    error: ranking.error,
    loading: ranking.loading,
    manualCount: matches.length,
    query,
    rankEnabled,
    rankedCount: rankedEntries.length,
  });

  return (
    <div className="craft-subsection" aria-label="Anoint notable">
      <div className="craft-row">
        <span className="craft-label">Anoint</span>
        <span className="craft-current">{anoint ?? "None"}</span>
        {anoint !== null && (
          <button
            type="button"
            disabled={disabled}
            aria-label="Clear anoint"
            onClick={() => {
              void onChange(null);
            }}
          >
            Clear
          </button>
        )}
      </div>
      {!canBrowse && (
        <p className="muted item-control-hint">Load game data to search passive tree notables.</p>
      )}
      {canBrowse && (
        <>
          {rankAnoints !== undefined && (
            <AnointRankControls
              enabled={rankEnabled}
              stat={stat}
              disabled={disabled}
              ranking={ranking}
              onToggle={setRankEnabled}
              onStatChange={setStat}
            />
          )}
          <input
            type="search"
            aria-label="Search anoint notable"
            placeholder="Search notable by name, stat, or oil..."
            value={query}
            disabled={disabled}
            onChange={(event) => {
              setQuery(event.target.value);
            }}
          />
          {showNoMatches && <p className="muted item-control-hint">No matching notables.</p>}
          {rankEnabled && rankedEntries.length > 0 && (
            <RankedAnointList
              entries={rankedEntries}
              disabled={disabled}
              onSelect={(name) => {
                void selectNotable(name);
              }}
            />
          )}
          {!rankEnabled && matches.length > 0 && (
            <ManualAnointList
              matches={matches}
              disabled={disabled}
              onSelect={(name) => {
                void selectNotable(name);
              }}
            />
          )}
        </>
      )}
    </div>
  );
}

export { AnointPicker };
