import type { BaseItemOption, Game } from "../../backend/types";
import { useEffect, useState } from "react";

interface Loaded {
  readonly game: Game;
  readonly bases: readonly BaseItemOption[];
}

const NO_BASES: readonly BaseItemOption[] = [];

async function fetchBases(
  listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>,
  game: Game,
): Promise<Loaded> {
  try {
    return { bases: await listBaseItems(game), game };
  } catch {
    return { bases: NO_BASES, game };
  }
}

/** The base items of the game. They load when `enabled` becomes true and when the game changes. */
function useBaseItems(
  listBaseItems: (game: Game) => Promise<readonly BaseItemOption[]>,
  game: Game,
  enabled: boolean,
): readonly BaseItemOption[] {
  const [loaded, setLoaded] = useState<Loaded>();
  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      const result = await fetchBases(listBaseItems, game);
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
  }, [enabled, game, listBaseItems]);
  if (loaded?.game === game) {
    return loaded.bases;
  }
  return NO_BASES;
}

export { useBaseItems };
