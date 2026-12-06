// Resolves PoE 2 skill/support gem icons and hover artwork from exported SkillAssets manifests.

// Internal mutable maps accumulate index entries once per manifest.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GameAssetManifest, SpriteRect } from "../../../backend/types";

interface ExactAtlasIndex {
  readonly byLowerKey: ReadonlyMap<string, SpriteRect>;
  readonly byNormKey: ReadonlyMap<string, SpriteRect>;
}

const ATLAS_INDEX_CACHE = new WeakMap<Readonly<Record<string, SpriteRect>>, ExactAtlasIndex>();

const ROMAN_SUFFIX = /\s+(?:I|II|III|IV|V)$/u;

function normalizeFullKey(raw: string): string {
  return raw.toLowerCase().replaceAll(/[^a-z0-9]+/gu, "");
}

function stripRomanTier(raw: string): string {
  return raw.trim().replace(ROMAN_SUFFIX, "").trim();
}

function createAtlasIndex(atlas: Readonly<Record<string, SpriteRect>>): ExactAtlasIndex {
  const byLowerKey = new Map<string, SpriteRect>();
  const byNormKey = new Map<string, SpriteRect>();
  for (const [key, rect] of Object.entries(atlas)) {
    byLowerKey.set(key.toLowerCase(), rect);
    const norm = normalizeFullKey(key);
    if (norm !== "" && !byNormKey.has(norm)) {
      byNormKey.set(norm, rect);
    }
  }
  return { byLowerKey, byNormKey };
}

function buildAtlasIndex(atlas: Readonly<Record<string, SpriteRect>>): ExactAtlasIndex {
  const cached = ATLAS_INDEX_CACHE.get(atlas);
  if (cached !== undefined) {
    return cached;
  }
  const built = createAtlasIndex(atlas);
  ATLAS_INDEX_CACHE.set(atlas, built);
  return built;
}

function lookupExactKey(
  atlas: Readonly<Record<string, SpriteRect>>,
  index: ExactAtlasIndex,
  key: string | undefined,
): SpriteRect | undefined {
  if (key === undefined || key === "") {
    return undefined;
  }
  return atlas[key] ?? index.byLowerKey.get(key.toLowerCase());
}

function findMappedIconKey(
  skillIcons: Readonly<Record<string, string>>,
  skillId: string,
): string | undefined {
  const direct = skillIcons[skillId];
  if (direct !== undefined) {
    return direct;
  }
  const lowerId = skillId.toLowerCase();
  const matched = Object.entries(skillIcons).find(([id]) => id.toLowerCase() === lowerId);
  if (matched === undefined) {
    return undefined;
  }
  const [, iconKey] = matched;
  return iconKey;
}

function lookupSkillIconMapping(
  manifest: GameAssetManifest,
  index: ExactAtlasIndex,
  skillId: string | undefined,
): SpriteRect | undefined {
  if (skillId === undefined || skillId === "" || manifest.skill_icons === undefined) {
    return undefined;
  }
  return lookupExactKey(
    manifest.gem_icons,
    index,
    findMappedIconKey(manifest.skill_icons, skillId),
  );
}

function addFullNameCandidates(candidates: string[], raw: string): void {
  const norm = normalizeFullKey(raw);
  for (const token of [norm, `${norm}player`]) {
    if (token !== "" && !candidates.includes(token)) {
      candidates.push(token);
    }
  }
}

function safeNormalizedCandidates(nameSpec: string, skillId?: string): readonly string[] {
  const candidates: string[] = [];
  if (skillId !== undefined && skillId !== "") {
    const normId = normalizeFullKey(skillId);
    if (normId !== "") {
      candidates.push(normId);
    }
  }
  addFullNameCandidates(candidates, nameSpec);
  addFullNameCandidates(candidates, stripRomanTier(nameSpec));
  return candidates;
}

function lookupNormalizedFullKey(
  index: ExactAtlasIndex,
  nameSpec: string,
  skillId?: string,
): SpriteRect | undefined {
  for (const token of safeNormalizedCandidates(nameSpec, skillId)) {
    const hit = index.byNormKey.get(token);
    if (hit !== undefined) {
      return hit;
    }
  }
  return undefined;
}

/**
 * Resolves a PoE 2 gem icon `SpriteRect` via `manifest.skill_icons[skillId]` first, then safe
 * exact `skillId` or full-key matches in `manifest.gem_icons` (no fuzzy basename/prefix matching).
 */
function resolveGemIcon(
  manifest: GameAssetManifest | undefined,
  nameSpec: string,
  skillId?: string,
): SpriteRect | undefined {
  if (manifest === undefined) {
    return undefined;
  }
  const atlas = manifest.gem_icons;
  const index = buildAtlasIndex(atlas);
  return (
    lookupSkillIconMapping(manifest, index, skillId) ??
    lookupExactKey(atlas, index, skillId) ??
    lookupExactKey(atlas, index, nameSpec) ??
    lookupNormalizedFullKey(index, nameSpec, skillId)
  );
}

/** Resolves a PoE 2 gem hover background `SpriteRect` by exact `skillId` or normalized name. */
function resolveGemBackground(
  manifest: GameAssetManifest | undefined,
  nameSpec: string,
  skillId?: string,
): SpriteRect | undefined {
  if (manifest === undefined) {
    return undefined;
  }
  const atlas = manifest.gem_backgrounds;
  const index = buildAtlasIndex(atlas);
  return (
    lookupExactKey(atlas, index, skillId) ??
    lookupExactKey(atlas, index, nameSpec) ??
    lookupNormalizedFullKey(index, nameSpec, skillId)
  );
}

export { resolveGemBackground, resolveGemIcon };
