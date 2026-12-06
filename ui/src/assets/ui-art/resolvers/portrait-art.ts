import type { Game, GameAssetManifest } from "../../../backend/types";
import { assetUrl } from "../../asset-url";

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

function lookupPortraitPath(
  portraits: Readonly<Record<string, string>>,
  rawName: string | null | undefined,
): string | undefined {
  if (rawName === null || rawName === undefined) {
    return undefined;
  }
  const trimmed = rawName.trim();
  if (EMPTY_ASCENDANCIES.has(trimmed.toLowerCase())) {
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
  game: Game,
  manifest: GameAssetManifest | undefined,
  names: PortraitNames,
): string | undefined {
  if (manifest === undefined) {
    return undefined;
  }
  const relativePath =
    lookupPortraitPath(manifest.ascendancy_portraits, names.ascendClassName) ??
    lookupPortraitPath(manifest.ascendancy_portraits, names.className);
  if (relativePath === undefined) {
    return undefined;
  }
  return assetUrl(game, relativePath);
}

export { resolvePortraitUrl };
