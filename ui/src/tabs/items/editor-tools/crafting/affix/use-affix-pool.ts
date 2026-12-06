// Debounce delay and counter step read clearer as numeric literals.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  AffixQuery,
  AffixSource,
  AffixType,
  Game,
  ItemAffixPool,
} from "../../../../../backend/types";
import { useCallback, useEffect, useRef, useState } from "react";
import { FALLBACK_SOURCES } from "./affix-format";
import { errorMessage } from "../../../../../backend/ipc";

type AvailableAffixesFn = (itemId: number, query?: AffixQuery) => Promise<ItemAffixPool>;
type AffixTypeFilter = "" | Extract<AffixType, "prefix" | "suffix">;
type AffixSourceFilter = "" | AffixSource;

const DEFAULT_DEBOUNCE_MS = 150;

function collectPoolSources(
  game: Game,
  pool: ItemAffixPool,
  previous: readonly AffixSource[],
): readonly AffixSource[] {
  const seen = new Set<AffixSource>(previous);
  for (const group of pool.groups) {
    seen.add(group.source);
  }
  if (seen.size === 0) {
    return FALLBACK_SOURCES[game];
  }
  return [...seen];
}

function buildAffixQuery(
  affixType: AffixTypeFilter,
  source: AffixSourceFilter,
  search: string,
): AffixQuery {
  const trimmed = search.trim();
  const query: {
    affix_type?: AffixType;
    search?: string;
    source?: AffixSource;
  } = {};
  if (affixType !== "") {
    query.affix_type = affixType;
  }
  if (source !== "") {
    query.source = source;
  }
  if (trimmed !== "") {
    query.search = trimmed;
  }
  return query;
}

function useDebouncedValue(value: string, delayMs: number): string {
  const [debounced, setDebounced] = useState(value);
  useEffect(() => {
    if (delayMs <= 0) {
      return (): void => {
        // Zero debounce returns the live value synchronously.
      };
    }
    const timer = globalThis.setTimeout(() => {
      setDebounced(value);
    }, delayMs);
    return (): void => {
      globalThis.clearTimeout(timer);
    };
  }, [delayMs, value]);
  if (delayMs <= 0) {
    return value;
  }
  return debounced;
}

interface UseAffixPoolOptions {
  readonly availableItemAffixes: AvailableAffixesFn | undefined;
  readonly buildRevision: number;
  readonly debounceMs?: number | undefined;
  readonly enabled: boolean;
  readonly game: Game;
  readonly itemId: number;
}

interface AffixPoolState {
  readonly affixType: AffixTypeFilter;
  readonly availableSources: readonly AffixSource[];
  readonly error: string;
  readonly loading: boolean;
  readonly pool: ItemAffixPool | undefined;
  readonly search: string;
  readonly source: AffixSourceFilter;
  readonly handleAffixTypeChange: (value: AffixTypeFilter) => void;
  readonly handleSearchChange: (value: string) => void;
  readonly handleSourceChange: (value: AffixSourceFilter) => void;
  readonly refresh: () => void;
}

interface FetchInput {
  readonly availableItemAffixes: AvailableAffixesFn;
  readonly game: Game;
  readonly isCurrent: () => boolean;
  readonly isUnfiltered: boolean;
  readonly itemId: number;
  readonly onError: (message: string) => void;
  readonly onLoading: (loading: boolean) => void;
  readonly onPool: (pool: ItemAffixPool) => void;
  readonly onSources: (updater: (prev: readonly AffixSource[]) => readonly AffixSource[]) => void;
  readonly query: AffixQuery;
}

function applyFetchedPool(input: FetchInput, next: ItemAffixPool): void {
  if (!input.isCurrent()) {
    return;
  }
  input.onPool(next);
  if (input.isUnfiltered) {
    input.onSources((prev) => collectPoolSources(input.game, next, prev));
  }
}

async function runAffixFetch(input: FetchInput): Promise<void> {
  input.onLoading(true);
  input.onError("");
  try {
    applyFetchedPool(input, await input.availableItemAffixes(input.itemId, input.query));
  } catch (error) {
    if (input.isCurrent()) {
      input.onError(errorMessage(error));
    }
  } finally {
    if (input.isCurrent()) {
      input.onLoading(false);
    }
  }
}

interface QueryDeps {
  readonly affixType: AffixTypeFilter;
  readonly availableItemAffixes: AvailableAffixesFn | undefined;
  readonly buildRevision: number;
  readonly debouncedSearch: string;
  readonly enabled: boolean;
  readonly game: Game;
  readonly itemId: number;
  readonly refreshTick: number;
  readonly source: AffixSourceFilter;
}

function useAffixPoolLoader(deps: QueryDeps): {
  readonly availableSources: readonly AffixSource[];
  readonly error: string;
  readonly loading: boolean;
  readonly pool: ItemAffixPool | undefined;
} {
  const [pool, setPool] = useState<ItemAffixPool>();
  const [sources, setSources] = useState<readonly AffixSource[]>(FALLBACK_SOURCES[deps.game]);
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
  const requestIdRef = useRef(0);

  useEffect(() => {
    if (!deps.enabled || deps.availableItemAffixes === undefined) {
      return (): void => {
        // Inactive picker skips affix pool fetches.
      };
    }
    requestIdRef.current += 1;
    const requestId = requestIdRef.current;
    let cancelled = false;
    const query = buildAffixQuery(deps.affixType, deps.source, deps.debouncedSearch);
    const isUnfiltered =
      deps.source === "" && deps.affixType === "" && deps.debouncedSearch.trim() === "";
    void runAffixFetch({
      availableItemAffixes: deps.availableItemAffixes,
      game: deps.game,
      isCurrent: () => !cancelled && requestId === requestIdRef.current,
      isUnfiltered,
      itemId: deps.itemId,
      onError: setError,
      onLoading: setLoading,
      onPool: setPool,
      onSources: setSources,
      query,
    });
    return (): void => {
      cancelled = true;
    };
  }, [
    deps.affixType,
    deps.availableItemAffixes,
    deps.buildRevision,
    deps.debouncedSearch,
    deps.enabled,
    deps.game,
    deps.itemId,
    deps.refreshTick,
    deps.source,
  ]);

  return { availableSources: sources, error, loading, pool };
}

/** Fetches filtered item affix pools with debounced search and stale-response cancellation. */
function useAffixPool({
  availableItemAffixes,
  buildRevision,
  debounceMs = DEFAULT_DEBOUNCE_MS,
  enabled,
  game,
  itemId,
}: UseAffixPoolOptions): AffixPoolState {
  const [affixType, setAffixType] = useState<AffixTypeFilter>("");
  const [source, setSource] = useState<AffixSourceFilter>("");
  const [search, setSearch] = useState("");
  const [refreshTick, setRefreshTick] = useState(0);
  const debouncedSearch = useDebouncedValue(search, debounceMs);
  const refresh = useCallback(() => {
    setRefreshTick((count) => count + 1);
  }, []);
  const loaded = useAffixPoolLoader({
    affixType,
    availableItemAffixes,
    buildRevision,
    debouncedSearch,
    enabled,
    game,
    itemId,
    refreshTick,
    source,
  });

  return {
    ...loaded,
    affixType,
    handleAffixTypeChange: setAffixType,
    handleSearchChange: setSearch,
    handleSourceChange: setSource,
    refresh,
    search,
    source,
  };
}

export { useAffixPool };
export {
  affixCraftLockReason,
  affixSlotLabel,
  affixSourceLabel,
  formatTierLabel,
} from "./affix-format";
export type { AffixSourceFilter, AffixTypeFilter, AvailableAffixesFn };
