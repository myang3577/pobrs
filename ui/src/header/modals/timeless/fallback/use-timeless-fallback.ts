import type { IpcClient, PowerMetric, TimelessModFilter } from "../../../../backend/types";
import { useEffect, useRef, useState } from "react";
import { POWER_STAT_OPTIONS } from "../../../../tree/toolbar/power/power-stats";
import { errorMessage } from "../../../../backend/ipc";

/** A choice of `Fallback Weight Mode`. */
interface FallbackStat {
  readonly label: string;
  readonly stat: string;
}

function fallbackStat(label: string, metric: PowerMetric): readonly FallbackStat[] {
  if (metric.kind === "stat") {
    return [{ label, stat: metric.stat }];
  }
  return [];
}

/** The power stats of the weights: upstream's list without Offence/Defence (`ignoreForItems`). */
const FALLBACK_STATS: readonly FallbackStat[] = POWER_STAT_OPTIONS.poe1.flatMap(
  ({ label, metric }) => fallbackStat(label, metric),
);

/** The saved `Fallback Weight Mode` of the first stat of the list. */
const FIRST_MODE = 1;

/**
 * The stat of the saved `Fallback Weight Mode` (`fallbackWeightModeIdx`, from 1), or the first
 * stat, as upstream selects it.
 */
function savedFallbackStat(mode: number | undefined): string {
  const [first] = FALLBACK_STATS;
  return FALLBACK_STATS[(mode ?? FIRST_MODE) - FIRST_MODE]?.stat ?? first?.stat ?? "";
}

/** The saved `Fallback Weight Mode` of the stat at `index` of the list. */
function fallbackMode(index: number): number {
  return index + FIRST_MODE;
}

/** Lethal Pride to Heroic Tragedy: their Legion passives have fixed values. */
const FIRST_FIXED_TYPE = 2;
const LAST_FIXED_TYPE = 6;

/**
 * Whether the Legion passives of `jewelType` roll their stats (`usesVariableRolls`): Glorious
 * Vanity and the Abyss jewels. A weight then scores each point of a roll, and a second weight the
 * roll of the second stat.
 */
function rollsStats(jewelType: number): boolean {
  return jewelType < FIRST_FIXED_TYPE || jewelType > LAST_FIXED_TYPE;
}

type WeightsHandler = (jewelType: number, weights: readonly TimelessModFilter[]) => void;

interface FallbackGenerator {
  readonly pending: boolean;
  readonly error: string | undefined;
  readonly handleGenerate: () => void;
}

/**
 * The generation of the fallback weights of `stat` (`Generate`). Only the last request updates the
 * list, and the list keeps the jewel type of its request.
 */
function useTimelessFallback(
  load: IpcClient["timelessFallbackWeights"],
  { jewelType, stat }: { readonly jewelType: number; readonly stat: string },
  onWeights: WeightsHandler,
): FallbackGenerator {
  const [pendingId, setPendingId] = useState<number>();
  const [error, setError] = useState<string>();
  const requestIdRef = useRef(Number.MIN_SAFE_INTEGER);
  useEffect(
    () => (): void => {
      requestIdRef.current += 1;
    },
    [],
  );
  function isCurrent(id: number): boolean {
    return requestIdRef.current === id;
  }
  async function run(
    id: number,
    request: { readonly jewelType: number; readonly stat: string },
  ): Promise<void> {
    try {
      const weights = await load({ jewel_type: request.jewelType, stat: request.stat });
      if (isCurrent(id)) {
        onWeights(request.jewelType, weights);
      }
    } catch (error_) {
      if (isCurrent(id)) {
        setError(errorMessage(error_));
      }
    } finally {
      if (isCurrent(id)) {
        setPendingId(undefined);
      }
    }
  }
  return {
    error,
    handleGenerate: () => {
      requestIdRef.current += 1;
      setPendingId(requestIdRef.current);
      setError(undefined);
      void run(requestIdRef.current, { jewelType, stat });
    },
    pending: pendingId !== undefined,
  };
}

export { FALLBACK_STATS, fallbackMode, rollsStats, savedFallbackStat, useTimelessFallback };
