import type { GemRanker, RankGems } from "./format-rank";
import type { GemRankingResult, RankGemsInput } from "../../../backend/types";
import { useEffect, useState } from "react";
import { errorMessage } from "../../../backend/ipc";

/** A finished request. `key` names the request and build revision that it answers. */
interface Outcome {
  readonly key: string;
  readonly result: GemRankingResult | undefined;
  readonly error: string;
}

interface GemRanking {
  /** The ranking of the current request. `undefined` while it loads or after it failed. */
  readonly result: GemRankingResult | undefined;
  readonly loading: boolean;
  /** Message of the failed current request. Empty when none failed. */
  readonly error: string;
}

const IDLE: GemRanking = { error: "", loading: false, result: undefined };

async function outcomeOf(rank: RankGems, input: RankGemsInput, key: string): Promise<Outcome> {
  try {
    return { error: "", key, result: await rank(input) };
  } catch (error) {
    return { error: errorMessage(error), key, result: undefined };
  }
}

/**
 * Requests the gem ranking of `input` for the build revision of `ranker`. A response to an older
 * gem slot, stat, or build revision never shows. Without `input`, it requests nothing.
 */
function useGemRanking(
  ranker: Pick<GemRanker, "buildRevision" | "rank">,
  input: RankGemsInput | undefined,
): GemRanking {
  const { buildRevision, rank } = ranker;
  const { gemIndex, groupIndex, stat } = input ?? {};
  const key = JSON.stringify([groupIndex, gemIndex, stat, buildRevision]);
  const [outcome, setOutcome] = useState<Outcome>();
  useEffect(() => {
    let live = true;
    async function load(request: RankGemsInput): Promise<void> {
      const next = await outcomeOf(rank, request, key);
      if (live) {
        setOutcome(next);
      }
    }
    if (groupIndex !== undefined && gemIndex !== undefined && stat !== undefined) {
      void load({ gemIndex, groupIndex, stat });
    }
    return (): void => {
      live = false;
    };
  }, [gemIndex, groupIndex, key, rank, stat]);
  if (input === undefined) {
    return IDLE;
  }
  if (outcome?.key !== key) {
    return { error: "", loading: true, result: undefined };
  }
  return { error: outcome.error, loading: false, result: outcome.result };
}

export { useGemRanking };
