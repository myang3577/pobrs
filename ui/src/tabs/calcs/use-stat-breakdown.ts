// Hook options contain functions and BuildView objects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BuildView, CalcsSkillTarget, Game, StatBreakdown } from "../../backend/types";
import { useCallback, useEffect, useMemo, useState } from "react";
import { calcsTargetKey } from "./inspect/inspect-target";
import { errorMessage } from "../../backend/ipc";

/** Backend query for the breakdown of one stat, with an optional skill to calculate it with. */
type GetStatBreakdown = (
  stat: string,
  target?: CalcsSkillTarget,
) => Promise<StatBreakdown | undefined>;

/** The stats that have a breakdown, and the stat whose breakdown is open. */
interface StatSelection {
  readonly selectableStats: ReadonlySet<string>;
  readonly selectedStat: string | undefined;
  readonly onSelectStat: (statKey: string) => void;
}

interface BreakdownRequest {
  readonly build: BuildView | undefined;
  readonly buildRevision: number;
  readonly getStatBreakdown: GetStatBreakdown;
  /** Skill of the breakdown. `undefined` uses the main skill of the build. */
  readonly target: CalcsSkillTarget | undefined;
  /** Selected stat. The parent owns it so that other views can select a stat. */
  readonly selectedStat: string | undefined;
  /** Selects a stat. Without a stat, it closes the breakdown. */
  readonly onSelectedStatChange: (stat?: string) => void;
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
  readonly target: CalcsSkillTarget | undefined;
  readonly targetKey: string;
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
  game: Game | undefined,
  request: Pick<BreakdownRequest, "buildRevision" | "target">,
): ActiveBreakdownQuery | undefined {
  const { buildRevision, target } = request;
  if (activeStat === undefined || game === undefined) {
    return undefined;
  }
  const targetKey = calcsTargetKey(target);
  return {
    game,
    key: `${activeStat}@${buildRevision}:${game}:${targetKey}`,
    stat: activeStat,
    target,
    targetKey,
  };
}

function previousBreakdownForStat(
  loaded: LoadedBreakdown | undefined,
  query: ActiveBreakdownQuery,
): StatBreakdown | undefined {
  if (
    loaded !== undefined &&
    loaded.stat === query.stat &&
    loaded.game === query.game &&
    loaded.targetKey === query.targetKey
  ) {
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

async function fetchBreakdownResult(
  fetchBreakdown: GetStatBreakdown,
  query: ActiveBreakdownQuery,
): Promise<LoadedBreakdown> {
  try {
    const breakdown = await fetchBreakdown(query.stat, query.target);
    return { ...query, breakdown, error: undefined };
  } catch (error) {
    return { ...query, breakdown: undefined, error: errorMessage(error) };
  }
}

function useBreakdownFetch(
  query: ActiveBreakdownQuery | undefined,
  getStatBreakdown: GetStatBreakdown,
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

function useSelectedStat(
  build: BuildView | undefined,
  selectedStat: string | undefined,
  onSelectedStatChange: (stat?: string) => void,
): {
  readonly activeStat: string | undefined;
  readonly closeBreakdown: () => void;
  readonly selection: StatSelection;
} {
  const selectableStats = useMemo<ReadonlySet<string>>(() => selectableOf(build), [build]);
  const activeStat = resolveActiveStat(selectedStat, selectableStats);
  const unsupported = selectedStat !== undefined && activeStat === undefined;
  useEffect(() => {
    if (unsupported) {
      onSelectedStatChange();
    }
  }, [onSelectedStatChange, unsupported]);
  const onSelectStat = useCallback(
    (statKey: string) => {
      if (activeStat === statKey) {
        onSelectedStatChange();
      } else {
        onSelectedStatChange(statKey);
      }
    },
    [activeStat, onSelectedStatChange],
  );
  const closeBreakdown = useCallback(() => {
    onSelectedStatChange();
  }, [onSelectedStatChange]);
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
  target,
  selectedStat,
  onSelectedStatChange,
}: BreakdownRequest): StatBreakdownController {
  const { activeStat, closeBreakdown, selection } = useSelectedStat(
    build,
    selectedStat,
    onSelectedStatChange,
  );
  // Depend on game and buildRevision so new build references at the same revision do not refetch.
  const game = build?.game;
  const query = useMemo(
    () => buildQuery(activeStat, game, { buildRevision, target }),
    [activeStat, game, buildRevision, target],
  );
  const loaded = useBreakdownFetch(query, getStatBreakdown);
  return { closeBreakdown, selectedStat: activeStat, selection, state: deriveState(query, loaded) };
}

export { useStatBreakdown };
export type { GetStatBreakdown, StatSelection };
