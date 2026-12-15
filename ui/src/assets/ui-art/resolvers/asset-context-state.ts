import type { Game, GameAssetManifest } from "../../../backend/types";
import { assetUrl, assetVersion } from "../../asset-url";
import { createContext, useContext } from "react";

interface AssetManifestContextValue {
  readonly game: Game;
  readonly manifest: GameAssetManifest | undefined;
  readonly assetRevision?: number | undefined;
  /** The passive tree version of the active build. Its tree art draws. */
  readonly treeVersion?: string | undefined;
}

const DEFAULT_CONTEXT: AssetManifestContextValue = {
  assetRevision: 0,
  game: "poe1",
  manifest: undefined,
};

const AssetManifestContext = createContext<AssetManifestContextValue>(DEFAULT_CONTEXT);

/** Reads the active game and optional visual asset manifest. Safe without a provider. */
function useAssetManifest(): AssetManifestContextValue {
  return useContext(AssetManifestContext);
}

/** Computes the active version token for an `AssetManifestContextValue`. */
function contextAssetVersion(assets: AssetManifestContextValue): string | undefined {
  return assetVersion(assets.manifest, assets.assetRevision);
}

/** Resolves a standalone `ui_icons` key to its versioned `pobrs-asset://` URL, or `undefined`. */
function resolveUiIconUrl(assets: AssetManifestContextValue, key: string): string | undefined {
  const relativePath = assets.manifest?.ui_icons[key];
  if (relativePath === undefined || relativePath === "") {
    return undefined;
  }
  return assetUrl(assets.game, relativePath, contextAssetVersion(assets));
}

export { AssetManifestContext, contextAssetVersion, resolveUiIconUrl, useAssetManifest };
export type { AssetManifestContextValue };
