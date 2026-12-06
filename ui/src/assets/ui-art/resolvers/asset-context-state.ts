import type { Game, GameAssetManifest } from "../../../backend/types";
import { createContext, useContext } from "react";
import { assetUrl } from "../../asset-url";

interface AssetManifestContextValue {
  readonly game: Game;
  readonly manifest: GameAssetManifest | undefined;
}

const DEFAULT_CONTEXT: AssetManifestContextValue = {
  game: "poe1",
  manifest: undefined,
};

const AssetManifestContext = createContext<AssetManifestContextValue>(DEFAULT_CONTEXT);

/** Reads the active game and optional visual asset manifest. Safe without a provider. */
function useAssetManifest(): AssetManifestContextValue {
  return useContext(AssetManifestContext);
}

/** Resolves a standalone `ui_icons` key to its `pobrs-asset://` URL, or `undefined` if absent. */
function resolveUiIconUrl(
  game: Game,
  manifest: GameAssetManifest | undefined,
  key: string,
): string | undefined {
  const relativePath = manifest?.ui_icons[key];
  if (relativePath === undefined || relativePath === "") {
    return undefined;
  }
  return assetUrl(game, relativePath);
}

export { AssetManifestContext, resolveUiIconUrl, useAssetManifest };
export type { AssetManifestContextValue };
