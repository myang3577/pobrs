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

interface AnointRankState {
  readonly result: AnointRankResult | undefined;
  readonly loading: boolean;
  readonly error: string;
}

interface CompletedAnointRank {
  readonly key: string;
  readonly stat: PowerStat;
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
  const { stat } = input;
  try {
    return { error: "", key, result: await rankAnoints(input), stat };
  } catch (error) {
    return { error: errorMessage(error), key, result: undefined, stat };
  }
}

function sameStatResult(
  completed: CompletedAnointRank | undefined,
  stat: PowerStat,
): AnointRankResult | undefined {
  if (completed?.stat !== stat) {
    return undefined;
  }
  return completed.result;
}

/**
 * While a request is pending, keeps the last result of the same stat so the list does not flash
 * away on each keystroke or build edit.
 */
function resolveRankState(
  request: { readonly active: boolean; readonly pending: boolean; readonly stat: PowerStat },
  completed: CompletedAnointRank | undefined,
): AnointRankState {
  if (!request.active) {
    return { error: "", loading: false, result: undefined };
  }
  if (request.pending || completed === undefined) {
    return { error: "", loading: true, result: sameStatResult(completed, request.stat) };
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

  const pending = query !== debounced || completed?.key !== key;
  return resolveRankState({ active, pending, stat }, completed);
}

export {
  ANOINT_RANK_STATS,
  MAX_ANOINT_RESULTS,
  formatDeltaText,
  formatRecipeLabel,
  useAnointRanking,
};
export type { AnointRankState, RankAnointsFn };
