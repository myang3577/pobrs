// Tauri payloads serialize Rust Option::None as null.
/* oxlint-disable unicorn/no-null */

import type { ItemRankStat, RankUniquesInput, UniqueRankingResult } from "../../../backend/types";
import { useEffect, useState } from "react";
import { errorMessage } from "../../../backend/ipc";

const QUERY_DEBOUNCE_MS = 200;

type RankUniquesFn = (input: RankUniquesInput) => Promise<UniqueRankingResult>;

interface UniqueRankingRequest {
  readonly enabled: boolean;
  readonly slot: string | undefined;
  readonly stat: ItemRankStat;
  readonly itemType: string;
  readonly query: string;
  readonly buildRevision: number;
}

interface UniqueRankingState {
  readonly result: UniqueRankingResult | undefined;
  readonly loading: boolean;
  readonly error: string;
}

interface FinishedRank {
  readonly key: string;
  readonly result: UniqueRankingResult | undefined;
  readonly error: string;
}

function nullableTrimmed(raw: string): string | null {
  const trimmed = raw.trim();
  if (trimmed === "") {
    return null;
  }
  return trimmed;
}

function activeSlotOf(
  rank: RankUniquesFn | undefined,
  enabled: boolean,
  slot: string | undefined,
): string | undefined {
  if (!enabled || rank === undefined || slot === undefined || slot === "") {
    return undefined;
  }
  return slot;
}

async function fetchRanking(
  rank: RankUniquesFn,
  input: RankUniquesInput,
  key: string,
): Promise<FinishedRank> {
  try {
    return { error: "", key, result: await rank(input) };
  } catch (error) {
    return { error: errorMessage(error), key, result: undefined };
  }
}

function useDebouncedValue(value: string, delayMs: number): string {
  const [debounced, setDebounced] = useState(value);
  useEffect(() => {
    const timer = setTimeout(() => {
      setDebounced(value);
    }, delayMs);
    return (): void => {
      clearTimeout(timer);
    };
  }, [delayMs, value]);
  return debounced;
}

function rankingStateOf(
  activeSlot: string | undefined,
  stale: boolean,
  finished: FinishedRank | undefined,
): UniqueRankingState {
  if (activeSlot === undefined) {
    return { error: "", loading: false, result: undefined };
  }
  if (stale || finished === undefined) {
    return { error: "", loading: true, result: undefined };
  }
  return { error: finished.error, loading: false, result: finished.result };
}

/** Opt-in unique ranking hook with query debouncing and stale-response cancellation. */
function useUniqueRanking(
  rank: RankUniquesFn | undefined,
  request: UniqueRankingRequest,
): UniqueRankingState {
  const { buildRevision, enabled, itemType, query, slot, stat } = request;
  const activeSlot = activeSlotOf(rank, enabled, slot);
  const debouncedQuery = useDebouncedValue(query, QUERY_DEBOUNCE_MS);
  const [finished, setFinished] = useState<FinishedRank>();
  const key = JSON.stringify([activeSlot ?? "", stat, itemType, debouncedQuery, buildRevision]);

  useEffect(() => {
    let live = true;
    async function run(): Promise<void> {
      if (activeSlot === undefined || rank === undefined) {
        return;
      }
      const next = await fetchRanking(
        rank,
        {
          itemType: nullableTrimmed(itemType),
          query: nullableTrimmed(debouncedQuery),
          slot: activeSlot,
          stat,
        },
        key,
      );
      if (live) {
        setFinished(next);
      }
    }
    if (activeSlot !== undefined && rank !== undefined) {
      void run();
    }
    return (): void => {
      live = false;
    };
  }, [activeSlot, debouncedQuery, itemType, key, rank, stat]);

  return rankingStateOf(activeSlot, query !== debouncedQuery || finished?.key !== key, finished);
}

export { useDebouncedValue, useUniqueRanking };
export type { RankUniquesFn };
