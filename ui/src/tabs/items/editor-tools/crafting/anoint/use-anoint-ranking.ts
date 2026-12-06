// Tauri payloads serialize Rust Option::None as JSON null.
/* oxlint-disable unicorn/no-null */

// Props carry readonly tree notable arrays and ranking entries.

import type {
  AnointRankEntry,
  AnointRankResult,
  PowerStat,
  RankAnointsInput,
} from "../../../../../backend/types";
import {
  deltaDirection,
  formatRelativeDelta,
  formatSignedDelta,
} from "../../../../skills/ranking/format-rank";
import { useEffect, useState } from "react";
import { errorMessage } from "../../../../../backend/ipc";
import { useDebouncedValue } from "../../../uniques/use-unique-ranking";

const MAX_ANOINT_RESULTS = 25;
const RANK_DEBOUNCE_MS = 200;

type RankAnointsFn = (input: RankAnointsInput) => Promise<AnointRankResult>;

const ANOINT_RANK_STATS: readonly PowerStat[] = ["combined_dps", "full_dps", "life", "es", "ehp"];

const ANOINT_STAT_LABELS: Readonly<Record<PowerStat, string>> = {
  combined_dps: "Combined DPS",
  dps: "Total DPS",
  ehp: "EHP",
  es: "ES",
  full_dps: "Full DPS",
  life: "Life",
};

interface AnointRankState {
  readonly result: AnointRankResult | undefined;
  readonly loading: boolean;
  readonly error: string;
}

interface CompletedAnointRank {
  readonly key: string;
  readonly result: AnointRankResult | undefined;
  readonly error: string;
}

function formatRecipeLabel(recipe: readonly string[]): string {
  return recipe
    .map((raw) =>
      raw
        .replace(/Oil$/u, "")
        .replace(/^Distilled\s*/u, "")
        .trim(),
    )
    .join(" • ");
}

function formatDeltaText(entry: AnointRankEntry): {
  readonly direction: "negative" | "neutral" | "positive";
  readonly text: string;
} {
  const signed = formatSignedDelta(entry.delta);
  const direction = deltaDirection(signed);
  if (entry.relative_delta === null) {
    return { direction, text: signed };
  }
  return { direction, text: `${signed} (${formatRelativeDelta(entry.relative_delta)})` };
}

function nullableQuery(trimmed: string): string | null {
  if (trimmed === "") {
    return null;
  }
  return trimmed;
}

async function fetchAnointRank(
  rankAnoints: RankAnointsFn,
  input: RankAnointsInput,
  key: string,
): Promise<CompletedAnointRank> {
  try {
    return { error: "", key, result: await rankAnoints(input) };
  } catch (error) {
    return { error: errorMessage(error), key, result: undefined };
  }
}

function resolveRankState(
  active: boolean,
  pending: boolean,
  completed: CompletedAnointRank | undefined,
): AnointRankState {
  if (!active) {
    return { error: "", loading: false, result: undefined };
  }
  if (pending || completed === undefined) {
    return { error: "", loading: true, result: undefined };
  }
  return { error: completed.error, loading: false, result: completed.result };
}

/** Opt-in anoint impact ranking hook with query debouncing and stale-response cancellation. */
function useAnointRanking(
  rankAnoints: RankAnointsFn | undefined,
  request: {
    readonly enabled: boolean;
    readonly stat: PowerStat;
    readonly query: string;
    readonly buildRevision: number;
  },
): AnointRankState {
  const { buildRevision, enabled, query, stat } = request;
  const debounced = useDebouncedValue(query, RANK_DEBOUNCE_MS);
  const [completed, setCompleted] = useState<CompletedAnointRank>();
  const active = enabled && rankAnoints !== undefined;
  const trimmed = debounced.trim();
  const key = JSON.stringify([stat, trimmed, buildRevision]);

  useEffect(() => {
    let live = true;
    async function load(): Promise<void> {
      if (!active || rankAnoints === undefined) {
        return;
      }
      const next = await fetchAnointRank(rankAnoints, { query: nullableQuery(trimmed), stat }, key);
      if (live) {
        setCompleted(next);
      }
    }
    if (active && rankAnoints !== undefined) {
      void load();
    }
    return (): void => {
      live = false;
    };
  }, [active, key, rankAnoints, stat, trimmed]);

  return resolveRankState(active, query !== debounced || completed?.key !== key, completed);
}

export {
  ANOINT_RANK_STATS,
  ANOINT_STAT_LABELS,
  MAX_ANOINT_RESULTS,
  formatDeltaText,
  formatRecipeLabel,
  useAnointRanking,
};
export type { AnointRankState, RankAnointsFn };
