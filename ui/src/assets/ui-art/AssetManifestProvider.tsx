// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { Game, GameAssetManifest } from "../../backend/types";
import type { JSX, ReactNode } from "react";
import { AssetManifestContext } from "./resolvers/asset-context-state";
import type { AssetManifestContextValue } from "./resolvers/asset-context-state";
import { useMemo } from "react";

interface AssetManifestProviderProps {
  readonly game: Game;
  readonly manifest: GameAssetManifest | undefined;
  readonly children?: ReactNode | undefined;
}

/** Provides the active game and optional exported visual asset manifest to all UI panels. */
function AssetManifestProvider({
  game,
  manifest,
  children,
}: AssetManifestProviderProps): JSX.Element {
  const value = useMemo<AssetManifestContextValue>(() => ({ game, manifest }), [game, manifest]);
  return <AssetManifestContext.Provider value={value}>{children}</AssetManifestContext.Provider>;
}

export { AssetManifestProvider };
