// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import { useEffect, useState } from "react";
import type { Game } from "../backend/types";
import { errorMessage } from "../backend/ipc";

type ListFn<TItem> = (game: Game) => Promise<readonly TItem[]>;

/** `unloaded`: no data of the game is loaded or the list is off. `ready`: the list may be empty. */
type GameListStatus = "error" | "loading" | "ready" | "unloaded";

interface GameList<TItem> {
  readonly items: readonly TItem[];
  readonly status: GameListStatus;
  /** The failure message when `status` is `error`. */
  readonly error: string | undefined;
}

interface GameListOptions {
  /** Whether the list is wanted, for example because its panel is open. */
  readonly enabled: boolean;
  /** Whether the data of the game is loaded. The list loads again when this becomes true. */
  readonly loaded: boolean;
}

interface Settled<TItem> {
  readonly game: Game;
  readonly items: readonly TItem[];
  readonly error: string | undefined;
}

async function settle<TItem>(list: ListFn<TItem>, game: Game): Promise<Settled<TItem>> {
  try {
    return { error: undefined, game, items: await list(game) };
  } catch (error) {
    return { error: errorMessage(error), game, items: [] };
  }
}

/** The last loaded list. It resets when the data of the game unloads. */
function useSettled<TItem>(
  list: ListFn<TItem>,
  game: Game,
  { enabled, loaded }: GameListOptions,
): Settled<TItem> | undefined {
  const active = enabled && loaded;
  const [settled, setSettled] = useState<Settled<TItem>>();
  const [wasLoaded, setWasLoaded] = useState(loaded);
  // Unloaded data drops the list, so a reload never shows the list of the old data.
  if (wasLoaded !== loaded) {
    setWasLoaded(loaded);
    if (!loaded) {
      setSettled(undefined);
    }
  }
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      const result = await settle(list, game);
      if (current) {
        setSettled(result);
      }
    }
    if (active) {
      void load();
    }
    return (): void => {
      current = false;
    };
  }, [active, game, list]);
  return settled;
}

/**
 * The list of a game, for example base items or gems. It loads when `enabled` is true and the
 * data of the game is `loaded`, and again when either the game or `loaded` changes.
 */
function useGameList<TItem>(
  list: ListFn<TItem>,
  game: Game,
  { enabled, loaded }: GameListOptions,
): GameList<TItem> {
  const settled = useSettled(list, game, { enabled, loaded });
  if (!loaded) {
    return { error: undefined, items: [], status: "unloaded" };
  }
  if (settled?.game !== game) {
    return { error: undefined, items: [], status: "loading" };
  }
  if (settled.error !== undefined) {
    return { error: settled.error, items: [], status: "error" };
  }
  return { error: undefined, items: settled.items, status: "ready" };
}

/** The message for a list that has no items to show yet, or `undefined` once it has items. */
function gameListNotice<TItem>(list: GameList<TItem>, noun: string): string | undefined {
  switch (list.status) {
    case "unloaded": {
      return `Load game data to list ${noun}.`;
    }
    case "loading": {
      return `Loading ${noun}...`;
    }
    case "error": {
      return `Could not load ${noun}: ${list.error ?? "unknown error"}`;
    }
    case "ready": {
      if (list.items.length === 0) {
        return `No ${noun} found.`;
      }
      return undefined;
    }
    default: {
      return undefined;
    }
  }
}

/** The ARIA role of the notice: an alert for a failure. */
function noticeRole<TItem>(list: GameList<TItem>): "alert" | undefined {
  if (list.status === "error") {
    return "alert";
  }
  return undefined;
}

export { gameListNotice, noticeRole, useGameList };
export type { GameList };
