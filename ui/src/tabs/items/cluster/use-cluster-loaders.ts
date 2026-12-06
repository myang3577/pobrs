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

/** Loads rollable cluster jewel notables and small-passive affixes with stale-response guards. */
function useClusterAffixPool(
  clusterJewelAffixes: (baseName: string, skillId: string) => Promise<ClusterJewelAffixPool>,
  baseName: string,
  skillId: string,
): {
  readonly affixPool: ClusterJewelAffixPool | undefined;
  readonly error: string;
  readonly loading: boolean;
} {
  const [affixPool, setAffixPool] = useState<ClusterJewelAffixPool>();
  const [loading, setLoading] = useState(false);
  const [error, setError] = useState("");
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
    void runLoad({
      fetch: async () => clusterJewelAffixes(baseName, skillId),
      isCurrent: () => !cancelled && requestId === requestIdRef.current,
      onData: setAffixPool,
      onError: setError,
      onLoading: setLoading,
    });
    return (): void => {
      cancelled = true;
    };
  }, [baseName, clusterJewelAffixes, skillId]);

  return { affixPool, error, loading };
}

export { useClusterAffixPool, useClusterCatalog };
