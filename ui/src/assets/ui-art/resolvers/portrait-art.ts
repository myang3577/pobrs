import type { AssetManifestContextValue } from "./asset-context-state";
import { assetUrl } from "../../asset-url";
import { contextAssetVersion } from "./asset-context-state";

const EMPTY_ASCENDANCIES = new Set(["", "none", "unascended"]);

interface PortraitNames {
  readonly ascendClassName: string | null | undefined;
  readonly className: string | null | undefined;
}

function slugifyPortraitKey(name: string): string {
  return name
    .trim()
    .toLowerCase()
    .replaceAll(/[^a-z0-9]+/gu, "_")
    .replaceAll(/^_+|_+$/gu, "");
}

function portraitKeyCandidates(trimmed: string): readonly string[] {
  const lower = trimmed.toLowerCase();
  const slug = slugifyPortraitKey(trimmed);
  const compact = lower.replaceAll(/[^a-z0-9]+/gu, "");
  return [trimmed, lower, slug, compact];
}

function normalizeAscendancyName(name: string | null | undefined): string | undefined {
  const trimmed = name?.trim() ?? "";
  if (EMPTY_ASCENDANCIES.has(trimmed.toLowerCase())) {
    return undefined;
  }
  return trimmed;
}

function lookupPortraitPath(
  portraits: Readonly<Record<string, string>>,
  trimmed: string | undefined,
): string | undefined {
  if (trimmed === undefined) {
    return undefined;
  }
  const key = portraitKeyCandidates(trimmed).find((candidate) => {
    const path = portraits[candidate];
    return path !== undefined && path !== "";
  });
  if (key === undefined) {
    return undefined;
  }
  return portraits[key];
}

/**
 * Resolves the active build's ascendancy portrait (falling back to base class portrait) against
 * `manifest.ascendancy_portraits`.
 */
function resolvePortraitUrl(
  assets: AssetManifestContextValue,
  names: PortraitNames,
): string | undefined {
  const { manifest } = assets;
  if (manifest === undefined) {
    return undefined;
  }
  const relativePath =
    lookupPortraitPath(
      manifest.ascendancy_portraits,
      normalizeAscendancyName(names.ascendClassName),
    ) ??
    lookupPortraitPath(manifest.ascendancy_portraits, normalizeAscendancyName(names.className));
  if (relativePath === undefined) {
    return undefined;
  }
  return assetUrl(assets.game, relativePath, contextAssetVersion(assets));
}

export { normalizeAscendancyName, resolvePortraitUrl };
