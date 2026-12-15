// Shared hooks and stat-impact sorting helpers for Enchant, Corrupt, and Add Implicit dialogs.
/* oxlint-disable typescript/prefer-readonly-parameter-types, unicorn/no-null */

import { useEffect, useMemo, useState } from "react";
import type { ItemAffixPreviews } from "../../../../backend/types";
import { useItemRanking } from "../../uniques/use-item-ranking";

const NONE = 0;

interface ModPreviewMap {
  readonly key: string;
  readonly slot: string | null;
  readonly byKey: ReadonlyMap<string, string | null>;
}

const EMPTY_PREVIEWS: ModPreviewMap = { byKey: new Map(), key: "", slot: null };

function errorMessage(err: unknown): string {
  if (err instanceof Error) {
    return err.message;
  }
  return String(err);
}

/** Loads one async backend query for `itemId`, tracking result and error state. */
function useAsyncItemQuery<TData>(
  itemId: number,
  query: ((id: number) => Promise<TData>) | undefined,
): { readonly data: TData | undefined; readonly error: string } {
  const [data, setData] = useState<TData>();
  const [error, setError] = useState("");
  useEffect(() => {
    let active = true;
    async function load(run: (id: number) => Promise<TData>): Promise<void> {
      try {
        const result = await run(itemId);
        if (active) {
          setData(result);
          setError("");
        }
      } catch (error_: unknown) {
        if (active) {
          setError(errorMessage(error_));
        }
      }
    }
    if (query !== undefined) {
      void load(query);
    }
    return (): void => {
      active = false;
    };
  }, [itemId, query]);
  return { data, error };
}

interface PreviewRankingInput {
  readonly cacheKey: string;
  readonly keys: readonly string[];
  readonly sortStat: string;
  readonly fetchPreviews: () => Promise<ItemAffixPreviews | undefined>;
}

/** Fetches candidate item preview texts and ranks them by `sortStat` impact. */
function useModPreviewRanking(input: PreviewRankingInput): {
  readonly previews: ModPreviewMap;
  readonly changes: ReadonlyMap<string, number | null>;
  readonly error: string;
} {
  const { cacheKey, fetchPreviews, keys, sortStat } = input;
  const [loaded, setLoaded] = useState<ModPreviewMap>(EMPTY_PREVIEWS);
  useEffect(() => {
    let active = true;
    async function load(run: () => Promise<ItemAffixPreviews | undefined>): Promise<void> {
      try {
        const res = await run();
        if (active && res !== undefined) {
          setLoaded({
            byKey: new Map(keys.map((entry, idx) => [entry, res.texts[idx] ?? null])),
            key: cacheKey,
            slot: res.slot,
          });
        }
      } catch {
        // Keep default order without stat ranking when previews fail.
      }
    }
    if (keys.length > NONE) {
      void load(fetchPreviews);
    }
    return (): void => {
      active = false;
    };
  }, [cacheKey, fetchPreviews, keys]);
  let previews = EMPTY_PREVIEWS;
  if (loaded.key === cacheKey) {
    previews = loaded;
  }
  const rankTexts = useMemo(
    () => [...previews.byKey.values()].filter((text): text is string => text !== null),
    [previews.byKey],
  );
  const ranking = useItemRanking({ slot: previews.slot, stat: sortStat, texts: rankTexts });
  return { changes: ranking.changes, error: ranking.error, previews };
}

function previewScore(
  key: string,
  previews: ModPreviewMap,
  changes: ReadonlyMap<string, number | null>,
): number {
  const text = previews.byKey.get(key);
  if (text === undefined || text === null) {
    return Number.NEGATIVE_INFINITY;
  }
  return changes.get(text) ?? Number.NEGATIVE_INFINITY;
}

interface SortByScoreOptions<TItem> {
  readonly items: readonly TItem[];
  readonly sortStat: string;
  readonly scoreOf: (item: TItem) => number;
}

/** Sorts `items` descending by stat-impact score when `sortStat` is selected. */
function sortByPreviewScore<TItem>(options: SortByScoreOptions<TItem>): readonly TItem[] {
  const { items, scoreOf, sortStat } = options;
  if (sortStat === "") {
    return items;
  }
  return items.toSorted((left, right) => {
    const leftVal = scoreOf(left);
    const rightVal = scoreOf(right);
    if (leftVal === rightVal) {
      return NONE;
    }
    return rightVal - leftVal;
  });
}

export type { ModPreviewMap };
export { previewScore, sortByPreviewScore, useAsyncItemQuery, useModPreviewRanking };
