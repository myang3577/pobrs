// An affix pool of an item, fetched again after each edit of the build.

import type { AffixQuery, ItemAffixPool } from "../../../../../backend/types";
import { useEffect, useState } from "react";
import { errorMessage } from "../../../../../backend/ipc";

interface AffixGroupsInput {
  readonly itemId: number;
  readonly query: AffixQuery;
  /** The build revision. A new revision loads the pool again. */
  readonly revision: number;
  readonly availableItemAffixes: (itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>;
}

interface Loaded {
  readonly key: string;
  readonly pool: ItemAffixPool;
}

interface AffixGroups {
  /** The pool of the query. `undefined` while it loads. */
  readonly pool: ItemAffixPool | undefined;
  /** The last pool that loaded. Each pool lists the same sources. */
  readonly last: ItemAffixPool | undefined;
  readonly error: string;
}

/** The pool of `loaded` when it is the pool of `key`. */
function poolOf(loaded: Loaded | undefined, key: string): ItemAffixPool | undefined {
  if (loaded?.key !== key) {
    return undefined;
  }
  return loaded.pool;
}

/** The affix pool of an item for a query. */
function useAffixGroups({
  itemId,
  query,
  revision,
  availableItemAffixes,
}: AffixGroupsInput): AffixGroups {
  const [loaded, setLoaded] = useState<Loaded>();
  const [error, setError] = useState("");
  const key = JSON.stringify([itemId, query, revision]);
  useEffect(() => {
    let active = true;
    async function load(): Promise<void> {
      try {
        const pool = await availableItemAffixes(itemId, query);
        if (active) {
          setLoaded({ key, pool });
          setError("");
        }
      } catch (error_) {
        if (active) {
          setError(errorMessage(error_));
        }
      }
    }
    void load();
    return (): void => {
      active = false;
    };
  }, [availableItemAffixes, itemId, key, query]);
  return { error, last: loaded?.pool, pool: poolOf(loaded, key) };
}

export { useAffixGroups };
