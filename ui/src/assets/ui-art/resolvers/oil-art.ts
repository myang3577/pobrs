import type { GameAssetManifest, SpriteRect } from "../../../backend/types";
import type { AssetManifestContextValue } from "./asset-context-state";
import { resolveUiIconUrl } from "./asset-context-state";

type ResolvedOilArt =
  | { readonly kind: "image"; readonly url: string }
  | { readonly kind: "sprite"; readonly rect: SpriteRect };

/** Strips trailing `Oil` or leading `Distilled` prefix for compact recipe chip display. */
function shortIngredientName(raw: string): string {
  return raw
    .replace(/Oil$/u, "")
    .replace(/^Distilled\s*/iu, "")
    .trim();
}

function toPascalOilKey(raw: string): string {
  const cleaned = raw.replaceAll(/\s+/gu, "");
  if (cleaned.endsWith("Oil")) {
    return cleaned;
  }
  return `${cleaned}Oil`;
}

function findCaseInsensitiveKey(
  icons: Readonly<Record<string, string>>,
  needle: string,
): string | undefined {
  return Object.keys(icons).find((key) => key.toLowerCase() === needle);
}

function findOilUiIconUrl(
  assets: AssetManifestContextValue,
  manifest: GameAssetManifest,
  rawName: string,
): string | undefined {
  const trimmed = rawName.trim();
  const pascal = toPascalOilKey(trimmed);
  const direct = resolveUiIconUrl(assets, trimmed) ?? resolveUiIconUrl(assets, pascal);
  if (direct !== undefined) {
    return direct;
  }
  const matched = findCaseInsensitiveKey(manifest.ui_icons, pascal.toLowerCase());
  if (matched === undefined) {
    return undefined;
  }
  return resolveUiIconUrl(assets, matched);
}

function findCaseInsensitiveRect(
  oils: Readonly<Record<string, SpriteRect>>,
  needle: string,
): SpriteRect | undefined {
  for (const [key, rect] of Object.entries(oils)) {
    if (key.toLowerCase() === needle) {
      return rect;
    }
  }
  return undefined;
}

/**
 * The Distilled Emotion art of the tree version of the build, as upstream loads it from the tree.
 * Only `PoE` 2 trees before 1.0 have it.
 */
function findEmotionSprite(
  manifest: GameAssetManifest,
  treeVersion: string | undefined,
  rawName: string,
): SpriteRect | undefined {
  if (treeVersion === undefined) {
    return undefined;
  }
  const oils = manifest.trees[treeVersion]?.sprites["oils"];
  if (oils === undefined) {
    return undefined;
  }
  const short = shortIngredientName(rawName);
  return oils[rawName.trim()] ?? oils[short] ?? findCaseInsensitiveRect(oils, short.toLowerCase());
}

/**
 * Resolves a PoE 1 Blight Oil (`ui_icons` PNG) or PoE 2 Distilled Emotion (`oils` sprite rect of
 * the tree version) from a recipe ingredient name.
 */
function resolveOilArt(
  assets: AssetManifestContextValue,
  rawName: string,
): ResolvedOilArt | undefined {
  const { manifest } = assets;
  if (manifest === undefined || rawName.trim() === "") {
    return undefined;
  }
  const uiUrl = findOilUiIconUrl(assets, manifest, rawName);
  if (uiUrl !== undefined) {
    return { kind: "image", url: uiUrl };
  }
  const sprite = findEmotionSprite(manifest, assets.treeVersion, rawName);
  if (sprite !== undefined) {
    return { kind: "sprite", rect: sprite };
  }
  return undefined;
}

export { resolveOilArt, shortIngredientName };
