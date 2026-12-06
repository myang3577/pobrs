// Tauri payloads serialize Rust Option::None as null.
/* oxlint-disable unicorn/no-null */

import type { ItemRankStat, RankUniquesInput, UniqueRankingResult } from "../../../backend/types";
import { useEffect, useState } from "react";
import { errorMessage } from "../../../backend/ipc";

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

/** Opt-in unique ranking hook with stale-response cancellation. */
function useUniqueRanking(
  rank: RankUniquesFn | undefined,
  request: UniqueRankingRequest,
): UniqueRankingState {
  const { buildRevision, enabled, itemType, query, slot, stat } = request;
  const activeSlot = activeSlotOf(rank, enabled, slot);
  const key = JSON.stringify([activeSlot ?? "", stat, itemType, query, buildRevision]);
  const [finished, setFinished] = useState<FinishedRank>();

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
          query: nullableTrimmed(query),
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
  }, [activeSlot, itemType, key, query, rank, stat]);

  if (activeSlot === undefined) {
    return { error: "", loading: false, result: undefined };
  }
  if (finished?.key !== key) {
    return { error: "", loading: true, result: undefined };
  }
  return { error: finished.error, loading: false, result: finished.result };
}

export { useUniqueRanking };
export type { RankUniquesFn };
