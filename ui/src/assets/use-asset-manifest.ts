// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, GameAssetManifest, IpcClient } from "../backend/types";
import { useEffect, useState } from "react";

interface CachedEntry {
  readonly client: IpcClient;
  readonly manifest: GameAssetManifest | undefined;
}

type ManifestCache = Readonly<Partial<Record<Game, CachedEntry>>>;

function isCacheHit(entry: CachedEntry | undefined, client: IpcClient): entry is CachedEntry {
  return entry !== undefined && entry.client === client;
}

async function fetchManifest(
  client: IpcClient,
  game: Game,
): Promise<GameAssetManifest | undefined> {
  try {
    return await client.getGameAssetManifest(game);
  } catch {
    // Missing or unreadable visual assets must not break gameplay calculations or tabs.
    return undefined;
  }
}

/**
 * Fetches and caches the exported visual asset manifest for `game` when its game data is loaded.
 *
 * Cancels stale in-flight requests when `game`, `loaded`, or `client` changes. Returns `undefined`
 * when unloaded, while loading, or when the loaded data directory has no `manifest.json`.
 */
function useGameAssetManifest(
  client: IpcClient,
  game: Game,
  loaded: boolean,
): GameAssetManifest | undefined {
  const [cache, setCache] = useState<ManifestCache>({});
  const cached = cache[game];
  const hit = isCacheHit(cached, client);

  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      const manifest = await fetchManifest(client, game);
      if (current) {
        setCache((prev) => ({ ...prev, [game]: { client, manifest } }));
      }
    }
    if (loaded && !hit) {
      void load();
    }
    return (): void => {
      current = false;
    };
  }, [client, game, hit, loaded]);

  if (!loaded || !hit) {
    return undefined;
  }
  return cached.manifest;
}

export { useGameAssetManifest };
