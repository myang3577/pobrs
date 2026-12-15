import type { AssetManifestContextValue } from "./asset-context-state";
import type { GameAssetManifest } from "../../../backend/types";
import { resolveUiIconUrl } from "./asset-context-state";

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

/**
 * Resolves the `ui_icons` PNG of a PoE 1 Blight Oil from a recipe ingredient name. The PoE 2 1.0
 * tree has no Distilled Emotion art.
 */
function resolveOilIconUrl(assets: AssetManifestContextValue, rawName: string): string | undefined {
  const { manifest } = assets;
  if (manifest === undefined || rawName.trim() === "") {
    return undefined;
  }
  return findOilUiIconUrl(assets, manifest, rawName);
}

export { resolveOilIconUrl, shortIngredientName };
