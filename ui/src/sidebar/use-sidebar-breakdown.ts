// DOM nodes and events are mutable browser types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { IpcClient, StatBreakdown } from "../backend/types";
import { useCallback, useEffect, useState } from "react";
import type { RefObject } from "react";

/** Hover time before the sidebar asks for a breakdown. */
const HOVER_DELAY_MS = 180;
/** Gap between the sidebar edge and the popover. */
const POPOVER_GAP_PX = 8;
/** Matches the `max-height` of `.sidebar-breakdown-popover`. */
const POPOVER_MAX_HEIGHT_PX = 320;

type GetStatBreakdown = IpcClient["getStatBreakdown"];

interface PopoverAnchor {
  readonly left: number;
  readonly top: number;
}

interface HoveredStat {
  readonly stat: string;
  readonly anchor: PopoverAnchor;
}

/** The hovered stat and its loaded breakdown. */
interface ShownBreakdown extends HoveredStat {
  readonly breakdown: StatBreakdown;
}

/** Loaded breakdowns of one build revision. `undefined` marks a stat without a breakdown. */
interface BreakdownCache {
  readonly revision: number;
  readonly entries: ReadonlyMap<string, StatBreakdown | undefined>;
}

interface BreakdownCacheState {
  readonly cache: BreakdownCache;
  readonly setCache: (update: (prev: BreakdownCache) => BreakdownCache) => void;
}

/** The stat of the breakdown button that contains the target. */
function statButtonOf(
  target: EventTarget | null,
): { readonly stat: string; readonly button: Element } | undefined {
  if (!(target instanceof Element)) {
    return undefined;
  }
  const button = target.closest(".stat-select-btn");
  const stat = button?.closest<HTMLElement>(".stat-row")?.dataset["stat"];
  if (button === null || stat === undefined) {
    return undefined;
  }
  return { button, stat };
}

/** Beside the right edge of the sidebar, level with the row, and inside the window. */
function anchorOf(button: Element, sidebar: Element): PopoverAnchor {
  const row = button.getBoundingClientRect();
  const lowest = window.innerHeight - POPOVER_MAX_HEIGHT_PX - POPOVER_GAP_PX;
  return {
    left: sidebar.getBoundingClientRect().right + POPOVER_GAP_PX,
    top: Math.max(POPOVER_GAP_PX, Math.min(row.top, lowest)),
  };
}

/** The stat under the pointer. The hover of the same stat keeps its anchor. */
function nextHover(
  prev: HoveredStat | undefined,
  found: ReturnType<typeof statButtonOf>,
  sidebar: Element,
): HoveredStat | undefined {
  if (found === undefined) {
    return undefined;
  }
  if (prev?.stat === found.stat) {
    return prev;
  }
  return { anchor: anchorOf(found.button, sidebar), stat: found.stat };
}

function shownBreakdown(
  hovered: HoveredStat | undefined,
  cache: BreakdownCache,
): ShownBreakdown | undefined {
  if (hovered === undefined) {
    return undefined;
  }
  const breakdown = cache.entries.get(hovered.stat);
  if (breakdown === undefined) {
    return undefined;
  }
  return { ...hovered, breakdown };
}

/** Asks for the breakdown of the hovered stat after the hover delay, once per build revision. */
function useBreakdownFetch(
  getStatBreakdown: GetStatBreakdown,
  stat: string | undefined,
  { cache, setCache }: BreakdownCacheState,
): void {
  const { revision } = cache;
  const known = stat !== undefined && cache.entries.has(stat);
  useEffect(() => {
    if (stat === undefined || known) {
      return (): void => {
        // Nothing to load.
      };
    }
    const loading = stat;
    let current = true;
    function store(breakdown?: StatBreakdown): void {
      // A result of an older hover or build revision is stale.
      if (!current) {
        return;
      }
      setCache((prev) => {
        if (prev.revision !== revision) {
          return prev;
        }
        return { entries: new Map(prev.entries).set(loading, breakdown), revision };
      });
    }
    async function load(): Promise<void> {
      try {
        store(await getStatBreakdown(loading));
      } catch {
        // Without loaded game data or a breakdown, the hover shows no popover.
        store();
      }
    }
    const timer = setTimeout(() => {
      void load();
    }, HOVER_DELAY_MS);
    return (): void => {
      current = false;
      clearTimeout(timer);
    };
  }, [getStatBreakdown, known, revision, setCache, stat]);
}

/** Follows the hover and keyboard focus of the breakdown buttons in the sidebar. */
function useHoveredStat(sidebarRef: RefObject<HTMLElement | null>): HoveredStat | undefined {
  const [hovered, setHovered] = useState<HoveredStat>();
  const handleHoverEnd = useCallback(() => {
    setHovered(undefined);
  }, []);
  useEffect(() => {
    const sidebar = sidebarRef.current;
    if (sidebar === null) {
      return handleHoverEnd;
    }
    const container = sidebar;
    function onHover(event: Event): void {
      const found = statButtonOf(event.target);
      setHovered((prev) => nextHover(prev, found, container));
    }
    container.addEventListener("mouseover", onHover);
    container.addEventListener("focusin", onHover);
    container.addEventListener("mouseleave", handleHoverEnd);
    container.addEventListener("focusout", handleHoverEnd);
    return (): void => {
      container.removeEventListener("mouseover", onHover);
      container.removeEventListener("focusin", onHover);
      container.removeEventListener("mouseleave", handleHoverEnd);
      container.removeEventListener("focusout", handleHoverEnd);
    };
  }, [handleHoverEnd, sidebarRef]);
  return hovered;
}

/**
 * The hovered or focused sidebar stat and its breakdown, loaded after the hover delay and cached
 * per build revision. A failed or missing breakdown shows nothing.
 */
function useSidebarBreakdown(
  sidebarRef: RefObject<HTMLElement | null>,
  getStatBreakdown: GetStatBreakdown,
  revision: number,
): ShownBreakdown | undefined {
  const hovered = useHoveredStat(sidebarRef);
  const [cache, setCache] = useState<BreakdownCache>({ entries: new Map(), revision });
  if (cache.revision !== revision) {
    setCache({ entries: new Map(), revision });
  }
  useBreakdownFetch(getStatBreakdown, hovered?.stat, { cache, setCache });
  return shownBreakdown(hovered, cache);
}

export { HOVER_DELAY_MS, useSidebarBreakdown };
export type { GetStatBreakdown };
