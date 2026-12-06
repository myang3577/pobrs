// Hook options contain functions and BuildView objects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, StatBreakdown } from "../../backend/types";
import { useCallback, useEffect, useMemo, useState } from "react";
import type { StatSelection } from "../../stats/StatRows";
import { errorMessage } from "../../backend/ipc";

interface BreakdownRequest {
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  readonly getStatBreakdown: ((stat: string) => Promise<StatBreakdown | undefined>) | undefined;
}

interface BreakdownState {
  readonly status: "error" | "loading" | "ready";
  readonly breakdown: StatBreakdown | undefined;
  readonly error: string | undefined;
}

interface LoadedBreakdown {
  readonly key: string;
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

function makeRequestKey(
  activeStat: string | undefined,
  build: BuildView | undefined,
  buildRevision: number,
): string | undefined {
  if (activeStat === undefined || build === undefined) {
    return undefined;
  }
  return `${activeStat}@${buildRevision}:${build.game}`;
}

function deriveState(
  requestKey: string | undefined,
  loaded: LoadedBreakdown | undefined,
): BreakdownState {
  if (requestKey === undefined) {
    return { breakdown: undefined, error: undefined, status: "ready" };
  }
  if (loaded?.key !== requestKey) {
    return { breakdown: undefined, error: undefined, status: "loading" };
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
  stat: string,
  key: string,
): Promise<LoadedBreakdown> {
  try {
    const breakdown = await fetchBreakdown(stat);
    return { breakdown, error: undefined, key };
  } catch (error) {
    return { breakdown: undefined, error: errorMessage(error), key };
  }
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
  const [selectedStat, setSelectedStat] = useState<string>();
  const [loaded, setLoaded] = useState<LoadedBreakdown>();

  const selectableStats = useMemo<ReadonlySet<string>>(() => {
    if (build === undefined || !build.evaluated || getStatBreakdown === undefined) {
      return EMPTY_SET;
    }
    return new Set(build.supported_breakdown_stats);
  }, [build, getStatBreakdown]);

  const activeStat = resolveActiveStat(selectedStat, selectableStats);
  const requestKey = makeRequestKey(activeStat, build, buildRevision);

  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      if (activeStat === undefined || requestKey === undefined || getStatBreakdown === undefined) {
        return;
      }
      const result = await fetchBreakdownResult(getStatBreakdown, activeStat, requestKey);
      if (current) {
        setLoaded(result);
      }
    }
    void load();
    return (): void => {
      current = false;
    };
  }, [activeStat, getStatBreakdown, requestKey]);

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

  return {
    closeBreakdown,
    selectedStat: activeStat,
    selection,
    state: deriveState(requestKey, loaded),
  };
}

export { useStatBreakdown };
