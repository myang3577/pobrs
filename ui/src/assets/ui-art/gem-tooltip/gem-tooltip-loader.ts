// Fetches, caches, and debounces gem tooltip requests for hover cards.

// Tauri IPC arguments use null for Rust `Option::None`.
/* oxlint-disable unicorn/no-null */

import type { GemSocket, GemTooltip, GemTooltipRequest } from "../../../backend/types/gems";
import { createContext, useContext, useEffect, useMemo, useState } from "react";
import type { Game } from "../../../backend/types";
import { errorMessage } from "../../../backend/ipc";

const TOOLTIP_DEBOUNCE_MS = 120;
/** Enough for all gems of a large build and a gem browser page. */
const MAX_CACHED_TOOLTIPS = 300;

type GemTooltipFetch = (request: GemTooltipRequest) => Promise<GemTooltip>;

/** Cached tooltip requests. A failed request is not cached, so a data load can fix it. */
interface GemTooltipLoader {
  readonly cached: (request: GemTooltipRequest) => GemTooltip | undefined;
  readonly load: (request: GemTooltipRequest) => Promise<GemTooltip>;
}

type GemTooltipState =
  | { readonly status: "loading" }
  | { readonly status: "ready"; readonly tooltip: GemTooltip }
  | { readonly status: "error"; readonly message: string };

/** The gem that a hover card shows. The active game comes from the asset context. */
interface GemTooltipTarget {
  readonly nameSpec: string;
  readonly gemId?: string | null | undefined;
  readonly skillId?: string | null | undefined;
  readonly level: number;
  readonly quality: number;
  /** The gem in the active build, for its bonuses. Absent for a gem that is in no group. */
  readonly socket?: GemSocket | undefined;
}

function requestKey(request: GemTooltipRequest): string {
  const { game, gemId, level, nameSpec, quality, skillId, socket } = request;
  return JSON.stringify([game, nameSpec, gemId, skillId, level, quality, socket]);
}

/** Wraps `fetch` with a bounded cache of the successful responses. */
function createGemTooltipLoader(fetch: GemTooltipFetch): GemTooltipLoader {
  const cache = new Map<string, GemTooltip>();
  return {
    cached: (request) => cache.get(requestKey(request)),
    load: async (request) => {
      const tooltip = await fetch(request);
      const [oldest] = cache.keys();
      if (cache.size >= MAX_CACHED_TOOLTIPS && oldest !== undefined) {
        cache.delete(oldest);
      }
      cache.set(requestKey(request), tooltip);
      return tooltip;
    },
  };
}

const GemTooltipContext = createContext<GemTooltipLoader | undefined>(undefined);

interface KeyedState {
  readonly key: string;
  readonly state: GemTooltipState;
}

const LOADING: GemTooltipState = { status: "loading" };
const UNAVAILABLE: GemTooltipState = { message: "Gem details are not available.", status: "error" };

function tooltipRequest(game: Game, target: GemTooltipTarget): GemTooltipRequest {
  const { level, nameSpec, quality } = target;
  return {
    game,
    gemId: target.gemId ?? null,
    level,
    nameSpec,
    quality,
    skillId: target.skillId ?? null,
    socket: target.socket ?? null,
  };
}

/** The gem at the position, when it has one. */
function socketAt(
  groupIndex: number | undefined,
  gemIndex: number | undefined,
): GemSocket | undefined {
  if (groupIndex === undefined || gemIndex === undefined) {
    return undefined;
  }
  return { gem_index: gemIndex, group_index: groupIndex };
}

/** Loads `request` and reports the ready or error state. */
async function loadInto(
  loader: GemTooltipLoader,
  request: GemTooltipRequest,
  report: (state: GemTooltipState) => void,
): Promise<void> {
  try {
    report({ status: "ready", tooltip: await loader.load(request) });
  } catch (error) {
    report({ message: errorMessage(error), status: "error" });
  }
}

function currentState(
  loader: GemTooltipLoader | undefined,
  request: GemTooltipRequest,
  entry: KeyedState | undefined,
): GemTooltipState {
  if (loader === undefined) {
    return UNAVAILABLE;
  }
  const cached = loader.cached(request);
  if (cached !== undefined) {
    return { status: "ready", tooltip: cached };
  }
  if (entry?.key === requestKey(request)) {
    return entry.state;
  }
  return LOADING;
}

/**
 * The tooltip of `target` in `game`. It reads the cache first, debounces the request, and drops
 * stale responses. Without a provider, the details are not available.
 */
function useGemTooltip(game: Game, target: GemTooltipTarget): GemTooltipState {
  const loader = useContext(GemTooltipContext);
  const { gemId, level, nameSpec, quality, skillId } = target;
  const groupIndex = target.socket?.group_index;
  const gemIndex = target.socket?.gem_index;
  const request = useMemo(
    () =>
      tooltipRequest(game, {
        gemId,
        level,
        nameSpec,
        quality,
        skillId,
        socket: socketAt(groupIndex, gemIndex),
      }),
    [game, gemId, gemIndex, groupIndex, level, nameSpec, quality, skillId],
  );
  const [entry, setEntry] = useState<KeyedState>();

  useEffect(() => {
    let active = true;
    const timer = globalThis.setTimeout(() => {
      if (loader === undefined || loader.cached(request) !== undefined) {
        return;
      }
      void loadInto(loader, request, (state) => {
        if (active) {
          setEntry({ key: requestKey(request), state });
        }
      });
    }, TOOLTIP_DEBOUNCE_MS);
    return (): void => {
      active = false;
      globalThis.clearTimeout(timer);
    };
  }, [loader, request]);

  return currentState(loader, request, entry);
}

export { GemTooltipContext, createGemTooltipLoader, useGemTooltip };
export type { GemTooltipFetch, GemTooltipState, GemTooltipTarget };
