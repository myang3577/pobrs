// DOM nodes and events are mutable browser types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BreakdownRefs, StatTarget } from "./use-stat-targets";
import type { CellBreakdown, IpcClient } from "../backend/types";
import { useEffect, useState } from "react";
import { useStatTargets, useUnpinOutside } from "./use-stat-targets";

/** Hover time before the sidebar asks for a breakdown. */
const HOVER_DELAY_MS = 180;
/** A pinned breakdown loads at once. */
const PIN_DELAY_MS = 0;

type GetSidebarBreakdown = IpcClient["getSidebarBreakdown"];

/** The breakdown that shows and whether a click pinned it. */
interface ShownBreakdown extends StatTarget {
  readonly breakdown: CellBreakdown;
  readonly pinned: boolean;
}

/** Loaded breakdowns of one build revision. `undefined` marks a stat without a breakdown. */
interface BreakdownCache {
  readonly revision: number;
  readonly entries: ReadonlyMap<string, CellBreakdown | undefined>;
}

/** A breakdown to load. */
interface FetchRequest {
  readonly key: string;
  readonly pinned: boolean;
}

function delayOf(target: FetchRequest | undefined): number {
  if (target?.pinned === true) {
    return PIN_DELAY_MS;
  }
  return HOVER_DELAY_MS;
}

/** Loads the breakdown of `target` once per build revision. A hover waits for the hover delay. */
function useBreakdownFetch(
  getSidebarBreakdown: GetSidebarBreakdown,
  target: FetchRequest | undefined,
  [cache, setCache]: readonly [
    BreakdownCache,
    (update: (prev: BreakdownCache) => BreakdownCache) => void,
  ],
): void {
  const { revision } = cache;
  const key = target?.key;
  const delay = delayOf(target);
  const known = key !== undefined && cache.entries.has(key);
  useEffect(() => {
    if (key === undefined || known) {
      return (): void => {
        // Nothing to load.
      };
    }
    const loadKey = key;
    let current = true;
    function store(breakdown?: CellBreakdown): void {
      // A result of an older target or build revision is stale.
      if (!current) {
        return;
      }
      setCache((prev) => {
        if (prev.revision !== revision) {
          return prev;
        }
        return { entries: new Map(prev.entries).set(loadKey, breakdown), revision };
      });
    }
    async function load(): Promise<void> {
      try {
        store(await getSidebarBreakdown(loadKey));
      } catch {
        // Without loaded game data or a breakdown, the stat shows no breakdown.
        store();
      }
    }
    const timer = setTimeout(() => {
      void load();
    }, delay);
    return (): void => {
      current = false;
      clearTimeout(timer);
    };
  }, [delay, getSidebarBreakdown, key, known, revision, setCache]);
}

function shownBreakdown(
  target: StatTarget | undefined,
  pinned: boolean,
  cache: BreakdownCache,
): ShownBreakdown | undefined {
  if (target === undefined || !target.row.isConnected) {
    return undefined;
  }
  const breakdown = cache.entries.get(target.key);
  if (breakdown === undefined) {
    return undefined;
  }
  return { ...target, breakdown, pinned };
}

/** What to load for `target`. A pinned breakdown loads at once. */
function fetchRequest(target: StatTarget | undefined, pinned: boolean): FetchRequest | undefined {
  if (target === undefined) {
    return undefined;
  }
  return { key: target.key, pinned };
}

interface SidebarBreakdown {
  /** The breakdown that shows: the pinned one, else the hovered one. */
  readonly shown: ShownBreakdown | undefined;
  /** The breakdown key of the pinned row. */
  readonly pinnedKey: string | undefined;
}

/** Whether a pinned stat can no longer show: its row unmounted or its breakdown is empty. */
function isStalePin(pinned: StatTarget | undefined, cache: BreakdownCache): boolean {
  if (pinned === undefined) {
    return false;
  }
  if (!pinned.row.isConnected) {
    return true;
  }
  return cache.entries.has(pinned.key) && cache.entries.get(pinned.key) === undefined;
}

/** Returns `pinned` while its row is connected and its breakdown is not known to be empty. */
function activePin(pinned: StatTarget | undefined, cache: BreakdownCache): StatTarget | undefined {
  if (isStalePin(pinned, cache)) {
    return undefined;
  }
  return pinned;
}

/**
 * The breakdown of the hovered or pinned sidebar stat, as upstream's sidebar breakdown: a hover
 * shows it, a click pins it, and a click outside it clears it. Breakdowns load after the hover
 * delay and stay cached for a build revision.
 */
function useSidebarBreakdown(
  refs: BreakdownRefs,
  getSidebarBreakdown: GetSidebarBreakdown,
  revision: number,
): SidebarBreakdown {
  const { clearPin, hovered, pinned, unpin } = useStatTargets(refs.sidebarRef);
  const [cache, setCache] = useState<BreakdownCache>({ entries: new Map(), revision });
  if (cache.revision !== revision) {
    setCache({ entries: new Map(), revision });
  }
  const activePinned = activePin(pinned, cache);
  useUnpinOutside(activePinned !== undefined, unpin, refs);
  useEffect(() => {
    if (isStalePin(pinned, cache)) {
      clearPin();
    }
  });
  const target = activePinned ?? hovered;
  useBreakdownFetch(getSidebarBreakdown, fetchRequest(target, activePinned !== undefined), [
    cache,
    setCache,
  ]);
  return {
    pinnedKey: activePinned?.key,
    shown: shownBreakdown(target, activePinned !== undefined, cache),
  };
}

export { HOVER_DELAY_MS, useSidebarBreakdown };
export type { ShownBreakdown };
