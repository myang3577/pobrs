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
  readonly get: (game: Game, sheetPath: string) => HTMLImageElement | undefined;
  /** The loaded standalone image at `relPath`, such as a `ui_icons` value. */
  readonly getUiImage: (game: Game, relPath: string) => HTMLImageElement | undefined;
  readonly status: (game: Game, sheetPath: string) => SheetStatus | undefined;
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

function sheetKey(game: Game, path: string): string {
  return `${game}/${path}`;
}

/** Creates a cache. Ready notifications are batched into one call per animation frame. */
function createSpriteSheetCache(): SpriteSheetCache {
  let entries = new Map<string, SheetEntry>();
  const listeners = new Set<SheetListener>();
  let pending = false;
  let generation = 0;
  let version = 0;

  function notify(): void {
    if (pending) {
      return;
    }
    pending = true;
    const scheduled = generation;
    scheduleFrame(() => {
      if (scheduled !== generation) {
        return;
      }
      pending = false;
      version += NEXT;
      for (const listener of listeners) {
        listener();
      }
    });
  }

  // The load handlers set the status of the entry, so it is mutable.
  // oxlint-disable-next-line typescript/prefer-readonly-parameter-types
  function watch(entry: SheetEntry): void {
    const owner = entries;
    entry.image.addEventListener("load", () => {
      entry.status = "ready";
      if (owner === entries) {
        notify();
      }
    });
    entry.image.addEventListener("error", () => {
      // A failed sheet stays failed, so the draw loop never retries it.
      entry.status = "failed";
    });
  }

  function load(key: string, url: string): SheetEntry | undefined {
    if (typeof Image === "undefined") {
      return undefined;
    }
    const entry: SheetEntry = { image: new Image(), status: "loading" };
    entry.image.decoding = "async";
    watch(entry);
    entries.set(key, entry);
    entry.image.src = url;
    return entry;
  }

  function get(game: Game, sheetPath: string): HTMLImageElement | undefined {
    const key = sheetKey(game, sheetPath);
    const entry = entries.get(key) ?? load(key, assetUrl(game, sheetPath));
    if (entry?.status === "ready") {
      return entry.image;
    }
    return undefined;
  }

  return {
    clear: (): void => {
      entries = new Map();
      pending = false;
      generation += NEXT;
    },
    get,
    getUiImage: get,
    status: (game, sheetPath) => entries.get(sheetKey(game, sheetPath))?.status,
    subscribe: (listener) => {
      listeners.add(listener);
      return (): void => {
        listeners.delete(listener);
      };
    },
    version: () => version,
  };
}

/** The cache of the app. The tree canvas redraws when it notifies. */
const spriteSheets = createSpriteSheetCache();

export { createSpriteSheetCache, spriteSheets };
