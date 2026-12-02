import { useEffect, useState } from "react";
import type { Game } from "../backend/types";

interface Loaded<TItem> {
  readonly game: Game;
  readonly items: readonly TItem[];
}

type ListFn<TItem> = (game: Game) => Promise<readonly TItem[]>;

async function fetchItems<TItem>(list: ListFn<TItem>, game: Game): Promise<Loaded<TItem>> {
  try {
    return { game, items: await list(game) };
  } catch {
    return { game, items: [] };
  }
}

/**
 * The list of a game, for example base items or gems. It loads when `enabled` becomes true and
 * when the game changes. The list is empty while it loads and when loading fails.
 */
function useGameList<TItem>(list: ListFn<TItem>, game: Game, enabled: boolean): readonly TItem[] {
  const [loaded, setLoaded] = useState<Loaded<TItem>>();
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      const result = await fetchItems(list, game);
      if (current) {
        setLoaded(result);
      }
    }
    if (enabled) {
      void load();
    }
    return (): void => {
      current = false;
    };
  }, [enabled, game, list]);
  if (loaded?.game === game) {
    return loaded.items;
  }
  return [];
}

export { useGameList };
