// Request sequence counters read clearer as numeric literals.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  ClusterJewelAffixPool,
  ClusterJewelCatalog,
  ClusterJewelDef,
} from "../../../backend/types";
import { useEffect, useRef, useState } from "react";
import { defaultJewelOf } from "./cluster-helpers";
import { errorMessage } from "../../../backend/ipc";

async function runLoad<TResult>(options: {
  readonly fetch: () => Promise<TResult>;
  readonly isCurrent: () => boolean;
  readonly onData: (data: TResult) => void;
  readonly onError: (message: string) => void;
  readonly onLoading: (loading: boolean) => void;
}): Promise<void> {
  options.onLoading(true);
  options.onError("");
  try {
    const data = await options.fetch();
    if (options.isCurrent()) {
      options.onData(data);
    }
  } catch (error) {
    if (options.isCurrent()) {
      options.onError(errorMessage(error));
    }
  } finally {
    if (options.isCurrent()) {
      options.onLoading(false);
    }
  }
}

/** Loads the `PoE` 1 cluster jewel catalog once and notifies the initial default jewel size. */
function useClusterCatalog(
  clusterJewelCatalog: () => Promise<ClusterJewelCatalog>,
  onInitialJewel: (jewel: ClusterJewelDef) => void,
): {
  readonly catalog: ClusterJewelCatalog | undefined;
  readonly error: string;
  readonly loading: boolean;
} {
  const [catalog, setCatalog] = useState<ClusterJewelCatalog>();
  const [loading, setLoading] = useState(true);
  const [error, setError] = useState("");
  const initRef = useRef(onInitialJewel);
  useEffect(() => {
    initRef.current = onInitialJewel;
  }, [onInitialJewel]);

  useEffect(() => {
    let cancelled = false;
    void runLoad({
      fetch: clusterJewelCatalog,
      isCurrent: () => !cancelled,
      onData: (next) => {
        setCatalog(next);
        const initial = defaultJewelOf(next);
        if (initial !== undefined) {
          initRef.current(initial);
        }
      },
      onError: setError,
      onLoading: setLoading,
    });
    return (): void => {
      cancelled = true;
    };
  }, [clusterJewelCatalog]);

  return { catalog, error, loading };
}

type ClusterAffixesFn = (baseName: string, skillId: string) => Promise<ClusterJewelAffixPool>;

interface LoadedAffixPool {
  readonly baseName: string;
  readonly error: string;
  readonly fetcher: ClusterAffixesFn;
  readonly pool: ClusterJewelAffixPool | undefined;
  readonly skillId: string;
}

interface PoolRequestContext {
  readonly baseName: string;
  readonly fetcher: ClusterAffixesFn;
  readonly isCurrent: () => boolean;
  readonly onSettled: (entry: LoadedAffixPool) => void;
  readonly skillId: string;
}

async function fetchClusterPool(context: PoolRequestContext): Promise<void> {
  const { baseName, fetcher, isCurrent, onSettled, skillId } = context;
  try {
    const pool = await fetcher(baseName, skillId);
    if (isCurrent()) {
      onSettled({ baseName, error: "", fetcher, pool, skillId });
    }
  } catch (error) {
    if (isCurrent()) {
      onSettled({ baseName, error: errorMessage(error), fetcher, pool: undefined, skillId });
    }
  }
}

function matchesLoadedPool(
  loaded: LoadedAffixPool | undefined,
  target: {
    readonly baseName: string;
    readonly fetcher: ClusterAffixesFn;
    readonly skillId: string;
  },
): loaded is LoadedAffixPool {
  return (
    loaded !== undefined &&
    loaded.baseName === target.baseName &&
    loaded.skillId === target.skillId &&
    loaded.fetcher === target.fetcher
  );
}

/** Loads rollable cluster jewel notables and small-passive affixes with stale-response guards. */
function useClusterAffixPool(
  clusterJewelAffixes: ClusterAffixesFn,
  baseName: string,
  skillId: string,
): {
  readonly affixPool: ClusterJewelAffixPool | undefined;
  readonly error: string;
  readonly loading: boolean;
} {
  const [loaded, setLoaded] = useState<LoadedAffixPool>();
  const requestIdRef = useRef(0);

  useEffect(() => {
    if (baseName === "" || skillId === "") {
      return (): void => {
        // Wait until both base size and enchantment skill are selected.
      };
    }
    requestIdRef.current += 1;
    const requestId = requestIdRef.current;
    let cancelled = false;
    function isCurrent(): boolean {
      return !cancelled && requestId === requestIdRef.current;
    }
    void fetchClusterPool({
      baseName,
      fetcher: clusterJewelAffixes,
      isCurrent,
      onSettled: setLoaded,
      skillId,
    });
    return (): void => {
      cancelled = true;
    };
  }, [baseName, clusterJewelAffixes, skillId]);

  if (baseName === "" || skillId === "") {
    return { affixPool: undefined, error: "", loading: false };
  }
  if (!matchesLoadedPool(loaded, { baseName, fetcher: clusterJewelAffixes, skillId })) {
    return { affixPool: undefined, error: "", loading: true };
  }
  return { affixPool: loaded.pool, error: loaded.error, loading: false };
}

export { useClusterAffixPool, useClusterCatalog };
