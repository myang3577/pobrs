// Hook options contain functions and BuildView objects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, Game, StatBreakdown } from "../../backend/types";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { StatSelection } from "../../stats/StatRows";
import { errorMessage } from "../../backend/ipc";

interface BreakdownRequest {
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  readonly getStatBreakdown: (stat: string) => Promise<StatBreakdown | undefined>;
}

interface BreakdownState {
  readonly status: "error" | "loading" | "ready";
  readonly breakdown: StatBreakdown | undefined;
  readonly error: string | undefined;
}

interface ActiveBreakdownQuery {
  readonly key: string;
  readonly stat: string;
  readonly game: Game;
}

interface LoadedBreakdown extends ActiveBreakdownQuery {
  readonly breakdown: StatBreakdown | undefined;
  readonly error: string | undefined;
}

interface StatBreakdownController {
  readonly selection: StatSelection;
  readonly selectedStat: string | undefined;
  readonly state: BreakdownState;
  readonly closeBreakdown: () => void;
}

const EMPTY_SET: ReadonlySet<string> = new Set();

function resolveActiveStat(
  selectedStat: string | undefined,
  selectableStats: ReadonlySet<string>,
): string | undefined {
  if (selectedStat !== undefined && selectableStats.has(selectedStat)) {
    return selectedStat;
  }
  return undefined;
}

function buildQuery(
  activeStat: string | undefined,
  build: BuildView | undefined,
  buildRevision: number,
): ActiveBreakdownQuery | undefined {
  if (activeStat === undefined || build === undefined) {
    return undefined;
  }
  return {
    game: build.game,
    key: `${activeStat}@${buildRevision}:${build.game}`,
    stat: activeStat,
  };
}

function previousBreakdownForStat(
  loaded: LoadedBreakdown | undefined,
  query: ActiveBreakdownQuery,
): StatBreakdown | undefined {
  if (loaded !== undefined && loaded.stat === query.stat && loaded.game === query.game) {
    return loaded.breakdown;
  }
  return undefined;
}

function deriveState(
  query: ActiveBreakdownQuery | undefined,
  loaded: LoadedBreakdown | undefined,
): BreakdownState {
  if (query === undefined) {
    return { breakdown: undefined, error: undefined, status: "ready" };
  }
  if (loaded?.key !== query.key) {
    // Keep the previous breakdown visible while refreshing the same stat on edit.
    return {
      breakdown: previousBreakdownForStat(loaded, query),
      error: undefined,
      status: "loading",
    };
  }
  if (loaded.error !== undefined) {
    return { breakdown: undefined, error: loaded.error, status: "error" };
  }
  return { breakdown: loaded.breakdown, error: undefined, status: "ready" };
}

function toggleStat(current: string | undefined, statKey: string): string | undefined {
  if (current === statKey) {
    return undefined;
  }
  return statKey;
}

async function fetchBreakdownResult(
  fetchBreakdown: (stat: string) => Promise<StatBreakdown | undefined>,
  query: ActiveBreakdownQuery,
): Promise<LoadedBreakdown> {
  try {
    const breakdown = await fetchBreakdown(query.stat);
    return { ...query, breakdown, error: undefined };
  } catch (error) {
    return { ...query, breakdown: undefined, error: errorMessage(error) };
  }
}

function useBreakdownFetch(
  query: ActiveBreakdownQuery | undefined,
  getStatBreakdown: (stat: string) => Promise<StatBreakdown | undefined>,
): LoadedBreakdown | undefined {
  const [loaded, setLoaded] = useState<LoadedBreakdown>();
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      if (query === undefined) {
        return;
      }
      const result = await fetchBreakdownResult(getStatBreakdown, query);
      if (current) {
        setLoaded(result);
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [getStatBreakdown, query]);
  return loaded;
}

function selectableOf(build: BuildView | undefined): ReadonlySet<string> {
  if (build === undefined || !build.evaluated) {
    return EMPTY_SET;
  }
  return new Set(build.supported_breakdown_stats);
}

function useSelectedStat(build: BuildView | undefined): {
  readonly activeStat: string | undefined;
  readonly closeBreakdown: () => void;
  readonly selection: StatSelection;
} {
  const [selectedStat, setSelectedStat] = useState<string>();
  const selectableStats = useMemo<ReadonlySet<string>>(() => selectableOf(build), [build]);
  const activeStat = resolveActiveStat(selectedStat, selectableStats);
  if (selectedStat !== undefined && activeStat === undefined) {
    setSelectedStat(undefined);
  }
  const onSelectStat = useCallback((statKey: string) => {
    setSelectedStat((current) => toggleStat(current, statKey));
  }, []);
  const closeBreakdown = useCallback(() => {
    setSelectedStat(undefined);
  }, []);
  const selection = useMemo<StatSelection>(
    () => ({ onSelectStat, selectableStats, selectedStat: activeStat }),
    [activeStat, onSelectStat, selectableStats],
  );
  return { activeStat, closeBreakdown, selection };
}

/**
 * Manages stat breakdown selection, async loading, stale-response guarding, and refreshes when
 * the active build changes.
 */
function useStatBreakdown({
  build,
  buildRevision,
  getStatBreakdown,
}: BreakdownRequest): StatBreakdownController {
  const { activeStat, closeBreakdown, selection } = useSelectedStat(build);
  const query = useMemo(
    () => buildQuery(activeStat, build, buildRevision),
    [activeStat, build, buildRevision],
  );
  const loaded = useBreakdownFetch(query, getStatBreakdown);
  return { closeBreakdown, selectedStat: activeStat, selection, state: deriveState(query, loaded) };
}

export { useStatBreakdown };
