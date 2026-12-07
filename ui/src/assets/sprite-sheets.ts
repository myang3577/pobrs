// Internal cache maps and entries are mutated inside this module only.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game } from "../backend/types";
import { assetUrl } from "./asset-url";

type SheetStatus = "loading" | "ready" | "failed";

interface SheetEntry {
  readonly image: HTMLImageElement;
  status: SheetStatus;
}

type SheetListener = () => void;

/** Non-blocking cache of the sprite sheets and the standalone images of the exported assets. */
interface SpriteSheetCache {
  /**
   * The loaded sheet at `sheetPath` under `assets/{game}/`. Starts the load on the first request.
   * Undefined while the sheet loads, after it fails, or where the environment has no `Image`.
   */
  readonly get: (game: Game, sheetPath: string, version?: string) => HTMLImageElement | undefined;
  /** The loaded standalone image at `relPath`, such as a `ui_icons` value. */
  readonly getUiImage: (
    game: Game,
    relPath: string,
    version?: string,
  ) => HTMLImageElement | undefined;
  readonly status: (game: Game, sheetPath: string, version?: string) => SheetStatus | undefined;
  /** Increments each time the listeners are told that sheets became ready. */
  readonly version: () => number;
  /** Calls `listener` after sheets become ready. Returns the unsubscribe function. */
  readonly subscribe: (listener: SheetListener) => () => void;
  /** Forgets every sheet and pending notification. Loads in flight no longer notify. */
  readonly clear: () => void;
}

/** Runs `task` before the next repaint, or soon where there are no animation frames. */
function scheduleFrame(task: () => void): void {
  if (typeof requestAnimationFrame === "function") {
    requestAnimationFrame(task);
    return;
  }
  queueMicrotask(task);
}

const NEXT = 1;

function sheetKey(game: Game, path: string, version = ""): string {
  return `${game}:${version}:${path}`;
}

interface CacheState {
  entries: Map<string, SheetEntry>;
  readonly activeVersions: Map<Game, string>;
  readonly listeners: Set<SheetListener>;
  pending: boolean;
  generation: number;
  version: number;
}

function flushNotifications(state: CacheState, scheduled: number): void {
  if (scheduled !== state.generation) {
    return;
  }
  state.pending = false;
  state.version += NEXT;
  for (const listener of state.listeners) {
    listener();
  }
}

function notifyCache(state: CacheState): void {
  if (state.pending) {
    return;
  }
  state.pending = true;
  const scheduled = state.generation;
  scheduleFrame(() => {
    flushNotifications(state, scheduled);
  });
}

function evictGameEntries(state: CacheState, game: Game, nextVersion: string): void {
  const previous = state.activeVersions.get(game);
  if (previous === nextVersion) {
    return;
  }
  state.activeVersions.set(game, nextVersion);
  if (previous === undefined) {
    return;
  }
  const prefix = `${game}:`;
  for (const key of state.entries.keys()) {
    if (key.startsWith(prefix)) {
      state.entries.delete(key);
    }
  }
}

interface PendingSheet {
  readonly entry: SheetEntry;
  readonly key: string;
  readonly owner: Map<string, SheetEntry>;
}

function isActiveEntry(state: CacheState, pending: PendingSheet): boolean {
  return pending.owner === state.entries && state.entries.get(pending.key) === pending.entry;
}

function markEntryReady(state: CacheState, pending: PendingSheet): void {
  if (!isActiveEntry(state, pending)) {
    return;
  }
  pending.entry.status = "ready";
  notifyCache(state);
}

async function handleSheetLoad(state: CacheState, pending: PendingSheet): Promise<void> {
  if (!isActiveEntry(state, pending)) {
    return;
  }
  if (typeof pending.entry.image.decode !== "function") {
    markEntryReady(state, pending);
    return;
  }
  // Pre-decode off the main thread so the first canvas drawImage does not stall WebKit.
  try {
    await pending.entry.image.decode();
    markEntryReady(state, pending);
  } catch {
    if (isActiveEntry(state, pending)) {
      pending.entry.status = "failed";
    }
  }
}

function startSheetLoad(state: CacheState, key: string, url: string): SheetEntry | undefined {
  if (typeof Image === "undefined") {
    return undefined;
  }
  const owner = state.entries;
  const entry: SheetEntry = { image: new Image(), status: "loading" };
  entry.image.decoding = "async";
  entry.image.addEventListener("load", () => {
    void handleSheetLoad(state, { entry, key, owner });
  });
  entry.image.addEventListener("error", () => {
    // A failed sheet stays failed for this version so the draw loop does not spin.
    entry.status = "failed";
  });
  state.entries.set(key, entry);
  entry.image.src = url;
  return entry;
}

/** Creates a cache. Ready notifications are batched into one call per animation frame. */
function createSpriteSheetCache(): SpriteSheetCache {
  const state: CacheState = {
    activeVersions: new Map(),
    entries: new Map(),
    generation: 0,
    listeners: new Set(),
    pending: false,
    version: 0,
  };

  function get(game: Game, sheetPath: string, assetRev?: string): HTMLImageElement | undefined {
    const normalizedVersion = assetRev ?? "";
    evictGameEntries(state, game, normalizedVersion);
    const key = sheetKey(game, sheetPath, normalizedVersion);
    const entry =
      state.entries.get(key) ?? startSheetLoad(state, key, assetUrl(game, sheetPath, assetRev));
    if (entry?.status === "ready") {
      return entry.image;
    }
    return undefined;
  }

  return {
    clear: (): void => {
      state.entries = new Map();
      state.activeVersions.clear();
      state.pending = false;
      state.generation += NEXT;
    },
    get,
    getUiImage: get,
    status: (game, sheetPath, assetRev) =>
      state.entries.get(sheetKey(game, sheetPath, assetRev))?.status,
    subscribe: (listener) => {
      state.listeners.add(listener);
      return (): void => {
        state.listeners.delete(listener);
      };
    },
    version: () => state.version,
  };
}

/** The cache of the app. The tree canvas redraws when it notifies. */
const spriteSheets = createSpriteSheetCache();

export { createSpriteSheetCache, spriteSheets };
