// Ranking maps are read-only; the rule still flags them.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import { useContext, useEffect, useState } from "react";
import type { ItemCardSource } from "../card/computed/item-cards";
import { ItemCards } from "../card/computed/item-cards";
import { errorMessage } from "../../../backend/ipc";
import { useDebouncedValue } from "../../../shared/use-debounced-value";

/** Changes of the sort stat by item text. An item that fits no slot has a null change. */
type Changes = ReadonlyMap<string, number | null>;

interface Ranking {
  /** The build, stat, and slot of the changes. */
  readonly key: string;
  readonly changes: Changes;
  readonly error: string;
}

interface RankingInput {
  /** The output stat. An empty text turns the ranking off. */
  readonly stat: string;
  readonly slot: string | null;
  /** Texts of the items to rank. Keep the array while its texts are the same. */
  readonly texts: readonly string[];
}

const NO_CHANGES: Changes = new Map();
/** Items of one request. */
const REQUEST_SIZE = 32;
const START = 0;
const DELAY_MS = 250;

/** Ranks the next texts of `input` that `ranking` does not have. */
async function rankStep(
  source: ItemCardSource,
  { slot, stat, texts }: RankingInput,
  ranking: Ranking,
): Promise<Ranking> {
  const { changes } = ranking;
  const missing = texts.filter((text) => !changes.has(text)).slice(START, REQUEST_SIZE);
  try {
    const values = await source.rankItems(stat, missing, slot);
    const next = new Map(changes);
    for (const [index, text] of missing.entries()) {
      // oxlint-disable-next-line unicorn/no-null -- A missing change is null, like in the response.
      next.set(text, values[index] ?? null);
    }
    return { ...ranking, changes: next };
  } catch (error) {
    return { ...ranking, error: errorMessage(error) };
  }
}

function currentRanking(ranking: Ranking | undefined, key: string): Ranking {
  if (ranking?.key === key) {
    return ranking;
  }
  return { changes: NO_CHANGES, error: "", key };
}

/** The change of a stat for each item. It fills up in steps. */
function useItemRanking(input: RankingInput): Pick<Ranking, "changes" | "error"> {
  const source = useContext(ItemCards);
  const texts = useDebouncedValue(input.texts, DELAY_MS);
  const { slot, stat } = input;
  const [ranking, setRanking] = useState<Ranking>();
  const key = JSON.stringify([source?.revision, stat, slot]);
  const { changes, error } = currentRanking(ranking, key);
  const done = stat === "" || error !== "" || texts.every((text) => changes.has(text));
  // Each step runs the effect again, so a new filter stops the ranking after the current request.
  useEffect(() => {
    let active = true;
    async function step(queries: ItemCardSource): Promise<void> {
      const next = await rankStep(queries, { slot, stat, texts }, { changes, error: "", key });
      if (active) {
        setRanking(next);
      }
    }
    if (source !== undefined && !done) {
      void step(source);
    }
    return (): void => {
      active = false;
    };
  }, [changes, done, key, slot, source, stat, texts]);
  return { changes, error };
}

export { useItemRanking };
export type { Changes };
