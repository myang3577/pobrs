// Loadout presets are in the local storage of the web view, under the path of the saved build.
// A rename or move of a build or folder moves their keys too.

import type { SavedKind } from "../../../backend/types";

const KEY_PATTERN = /^pobrs\.loadoutPresets\.(?<game>[^.]+)\.(?<tail>.*)$/u;
const SAVED_PREFIX = "saved.";
/** Tails of the keys that belong to no saved build. */
const UNSAVED_TAILS: ReadonlySet<string> = new Set(["Untitled", "unsaved"]);

interface Rename {
  readonly kind: SavedKind;
  readonly from: string;
  readonly to: string;
}

interface PresetMove {
  readonly oldKey: string;
  readonly newKey: string;
  readonly value: string;
  /** Whether the old key is from before saved and unsaved builds had separate names. */
  readonly legacy: boolean;
}

/** The path after the rename, or `undefined` when the rename does not touch `path`. */
function renamedPath({ kind, from, to }: Rename, path: string): string | undefined {
  if (path === from) {
    return to;
  }
  if (kind === "folder" && path.startsWith(`${from}/`)) {
    return `${to}${path.slice(from.length)}`;
  }
  return undefined;
}

interface StoredKey {
  readonly game: string;
  readonly path: string;
  /** Whether the key is from before saved and unsaved builds had separate names. */
  readonly legacy: boolean;
}

/** The build of a key of presets, or `undefined` for a key of no saved build. */
function parseKey(key: string): StoredKey | undefined {
  const groups = KEY_PATTERN.exec(key)?.groups;
  const game = groups?.["game"];
  const tail = groups?.["tail"];
  if (game === undefined || tail === undefined || UNSAVED_TAILS.has(tail)) {
    return undefined;
  }
  if (tail.startsWith(SAVED_PREFIX)) {
    return { game, legacy: false, path: tail.slice(SAVED_PREFIX.length) };
  }
  return { game, legacy: true, path: tail };
}

/** The move of the presets under `key`, or `undefined` when the rename does not touch them. */
function moveOf(rename: Rename, key: string): PresetMove | undefined {
  const stored = parseKey(key);
  const value = localStorage.getItem(key);
  const moved = stored && renamedPath(rename, stored.path);
  if (stored === undefined || moved === undefined || value === null) {
    return undefined;
  }
  const newKey = `pobrs.loadoutPresets.${stored.game}.${SAVED_PREFIX}${moved}`;
  return { legacy: stored.legacy, newKey, oldKey: key, value };
}

/**
 * Moves the presets of the builds that a rename moved, also the old-style keys. A key of the new
 * path replaces a key that is already there. Presets are not important enough to fail a rename,
 * so a full or missing storage leaves them where they are.
 */
function movePresets(kind: SavedKind, from: string, to: string): void {
  try {
    const keys = Object.keys(localStorage);
    const moves = keys
      .map((key) => moveOf({ from, kind, to }, key))
      .filter((move) => move !== undefined);
    for (const { oldKey } of moves) {
      localStorage.removeItem(oldKey);
    }
    // The old-style keys go first, so a key with the new style wins when both are there.
    for (const { newKey, value } of moves.toSorted(
      (left, right) => Number(right.legacy) - Number(left.legacy),
    )) {
      localStorage.setItem(newKey, value);
    }
  } catch {
    // Storage is full or not available.
  }
}

export { movePresets };
