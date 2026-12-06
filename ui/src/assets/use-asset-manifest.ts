// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { Game, GameAssetManifest, IpcClient } from "../backend/types";
import { useEffect, useState } from "react";

interface CachedEntry {
  readonly client: IpcClient;
  readonly revision: string;
  readonly manifest: GameAssetManifest | undefined;
}

type ManifestCache = Readonly<Partial<Record<Game, CachedEntry>>>;

type FetchResult =
  | { readonly ok: true; readonly manifest: GameAssetManifest | undefined }
  | { readonly ok: false };

function isCacheHit(
  entry: CachedEntry | undefined,
  client: IpcClient,
  revision: string,
): entry is CachedEntry {
  return entry !== undefined && entry.client === client && entry.revision === revision;
}

async function fetchManifest(client: IpcClient, game: Game): Promise<FetchResult> {
  try {
    return { manifest: await client.getGameAssetManifest(game), ok: true };
  } catch {
    // Missing or unreadable visual assets must not break gameplay calculations or tabs,
    // And transient IPC errors are not cached so subsequent reloads can retry.
    return { ok: false };
  }
}

interface ManifestRequest {
  readonly game: Game;
  readonly loaded: boolean;
  /** Changes when game data is reloaded or switches data directories, invalidating the cache. */
  readonly revision?: string | undefined;
}

/**
 * Fetches and caches the exported visual asset manifest for `game` when its game data is loaded.
 *
 * Invalidates the cached entry when `revision` or `client` changes, cancels stale in-flight
 * requests, and does not cache IPC failures.
 */
function useGameAssetManifest(
  client: IpcClient,
  request: ManifestRequest,
): GameAssetManifest | undefined {
  const { game, loaded, revision = "" } = request;
  const [cache, setCache] = useState<ManifestCache>({});
  const cached = cache[game];
  const hit = isCacheHit(cached, client, revision);

  useEffect(() => {
    let current = true;
    async function load(): Promise<void> {
      const result = await fetchManifest(client, game);
      if (current && result.ok) {
        setCache((prev) => ({ ...prev, [game]: { client, manifest: result.manifest, revision } }));
      }
    }
    if (loaded && !hit) {
      void load();
    }
    return (): void => {
      current = false;
    };
  }, [client, game, hit, loaded, revision]);

  if (!loaded || !hit) {
    return undefined;
  }
  return cached.manifest;
}

export { useGameAssetManifest };
