import type { RankSupportGems, SupportRanker } from "./format-rank";
import type { RankSupportGemsInput, SupportRankingResult } from "../../../backend/types";
import { useEffect, useState } from "react";
import { errorMessage } from "../../../backend/ipc";

/** A finished request. `key` names the request and build revision that it answers. */
interface Outcome {
  readonly key: string;
  readonly result: SupportRankingResult | undefined;
  readonly error: string;
}

interface SupportRanking {
  /** The ranking of the current request. `undefined` while it loads or after it failed. */
  readonly result: SupportRankingResult | undefined;
  readonly loading: boolean;
  /** Message of the failed current request. Empty when none failed. */
  readonly error: string;
}

async function outcomeOf(
  rank: RankSupportGems,
  input: RankSupportGemsInput,
  key: string,
): Promise<Outcome> {
  try {
    return { error: "", key, result: await rank(input) };
  } catch (error) {
    return { error: errorMessage(error), key, result: undefined };
  }
}

/**
 * Requests the support ranking of `input` for the build revision of `ranker`. A response to an
 * older group, stat, level, quality, or build revision never shows.
 */
function useSupportRanking(
  ranker: Pick<SupportRanker, "buildRevision" | "rank">,
  input: RankSupportGemsInput,
): SupportRanking {
  const { buildRevision, rank } = ranker;
  const { groupIndex, level, quality, stat } = input;
  const key = JSON.stringify([groupIndex, stat, level, quality, buildRevision]);
  const [outcome, setOutcome] = useState<Outcome>();
  useEffect(() => {
    let live = true;
    async function load(): Promise<void> {
      const next = await outcomeOf(rank, { groupIndex, level, quality, stat }, key);
      if (live) {
        setOutcome(next);
      }
    }
    void load();
    return (): void => {
      live = false;
    };
  }, [groupIndex, key, level, quality, rank, stat]);
  if (outcome?.key !== key) {
    return { error: "", loading: true, result: undefined };
  }
  return { error: outcome.error, loading: false, result: outcome.result };
}

export { useSupportRanking };
