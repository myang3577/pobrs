// Inline handlers are idiomatic React; option slices read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers, react-perf/jsx-no-new-function-as-prop */
/* oxlint-disable unicorn/no-null */

// Props carry readonly tree notable arrays and ranking entries.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { AnointRankEntry, Game } from "../../../../../backend/types";
import { MAX_ANOINT_RESULTS, useAnointRanking } from "./use-anoint-ranking";
import { useMemo, useState } from "react";
import type { AnointOption } from "./tree-notables";
import { AnointRankControls } from "./AnointRankControls";
import type { AnointRanking } from "./anoint-rank-settings";
import { AnointSlots } from "./AnointSlots";
import { DEFAULT_ANOINT_RANK_SETTINGS } from "./anoint-rank-settings";
import type { JSX } from "react";
import { ManualAnointList } from "./ManualAnointList";
import { RankedAnointList } from "./RankedAnointList";

const NO_RANKED_ENTRIES: readonly AnointRankEntry[] = [];

/** `PoE` 1 anoints use Blight oils; `PoE` 2 instills use Distilled Emotions. */
const SEARCH_PLACEHOLDERS: Readonly<Record<Game, string>> = {
  poe1: "Filter by name, stat, or oil…",
  poe2: "Filter by name, stat, or emotion…",
};

interface AnointPickerProps {
  readonly game: Game;
  /** Notables that the anoints allocate. */
  readonly anoints: readonly string[];
  /** Number of anoints that the item can have. */
  readonly slotCount: number;
  readonly notables: readonly AnointOption[];
  readonly buildRevision?: number | undefined;
  /** Impact ranking. `undefined` when the backend cannot rank this item. */
  readonly anointRanking?: AnointRanking | undefined;
  readonly disabled: boolean;
  readonly onChange: (slot: number, notable: string | null) => Promise<boolean>;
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

/** The ranking replaces the first anoint, so only that one has it. */
function rankingOfSlot(
  slot: number,
  ranking: AnointRanking | undefined,
): AnointRanking | undefined {
  if (slot === 0) {
    return ranking;
  }
  return undefined;
}

/** The anoint that the picker sets, up to `lastSlot`, and its ranking. */
function useAnointSlot(
  lastSlot: number,
  firstRanking: AnointRanking | undefined,
): {
  readonly anointRanking: AnointRanking | undefined;
  readonly settings: AnointRanking["settings"];
  readonly setChosenSlot: (slot: number) => void;
  readonly slot: number;
} {
  const [chosenSlot, setChosenSlot] = useState(0);
  const slot = Math.min(chosenSlot, lastSlot);
  const anointRanking = rankingOfSlot(slot, firstRanking);
  const settings = anointRanking?.settings ?? DEFAULT_ANOINT_RANK_SETTINGS;
  return { anointRanking, setChosenSlot, settings, slot };
}

/** Searchable notable picker for item Anoint / Instill (`Allocates <Notable>`). */
function AnointPicker({
  game,
  anoints,
  slotCount,
  notables,
  buildRevision = 0,
  anointRanking: firstRanking,
  disabled,
  onChange,
}: AnointPickerProps): JSX.Element {
  const [query, setQuery] = useState("");
  const { anointRanking, settings, setChosenSlot, slot } = useAnointSlot(
    Math.min(anoints.length, slotCount - 1),
    firstRanking,
  );
  const ranking = useAnointRanking(anointRanking?.rank, {
    buildRevision,
    enabled: settings.enabled,
    query,
    stat: settings.stat,
  });
  const matches = useMemo(() => filterManualNotables(notables, query), [notables, query]);

  async function selectNotable(name: string): Promise<void> {
    if (await onChange(slot, name)) {
      setQuery("");
    }
  }

  const canBrowse = notables.length > 0 || anointRanking !== undefined;
  const rankedEntries = ranking.result?.entries ?? NO_RANKED_ENTRIES;
  const showNoMatches = hasNoMatchingNotables({
    error: ranking.error,
    loading: ranking.loading,
    manualCount: matches.length,
    query,
    rankEnabled: settings.enabled,
    rankedCount: rankedEntries.length,
  });

  return (
    <div className="craft-subsection" aria-label="Anoint notable">
      <AnointSlots
        anoints={anoints}
        slotCount={slotCount}
        slot={slot}
        disabled={disabled}
        onChoose={setChosenSlot}
        onClear={(cleared) => {
          void onChange(cleared, null);
        }}
      />
      {!canBrowse && (
        <p className="muted item-control-hint">Load game data to search passive tree notables.</p>
      )}
      {canBrowse && (
        <>
          {anointRanking !== undefined && (
            <AnointRankControls
              settings={settings}
              disabled={disabled}
              ranking={ranking}
              onChange={(next) => {
                anointRanking.onSettingsChange(next);
              }}
            />
          )}
          <input
            type="search"
            aria-label="Search anoint notable"
            placeholder={SEARCH_PLACEHOLDERS[game]}
            value={query}
            disabled={disabled}
            onChange={(event) => {
              setQuery(event.target.value);
            }}
          />
          {showNoMatches && <p className="muted item-control-hint">No matching notables.</p>}
          {settings.enabled && rankedEntries.length > 0 && (
            <RankedAnointList
              entries={rankedEntries}
              disabled={disabled}
              onSelect={(name) => {
                void selectNotable(name);
              }}
            />
          )}
          {!settings.enabled && matches.length > 0 && (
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
