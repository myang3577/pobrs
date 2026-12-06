// Resolves PoE 2 skill/support gem icons and hover artwork from exported SkillAssets manifests.

// Internal mutable maps accumulate index entries once per manifest.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { GameAssetManifest, SpriteRect } from "../../../backend/types";

const SLICE_START = 0;

interface GemSpriteIndex {
  readonly byLowerKey: ReadonlyMap<string, SpriteRect>;
  readonly byNormKey: ReadonlyMap<string, SpriteRect>;
  readonly byBasename: ReadonlyMap<string, SpriteRect>;
  readonly byStem: ReadonlyMap<string, SpriteRect>;
}

interface MutableIndex {
  readonly byLowerKey: Map<string, SpriteRect>;
  readonly byNormKey: Map<string, SpriteRect>;
  readonly byBasename: Map<string, SpriteRect>;
  readonly byStem: Map<string, SpriteRect>;
}

const INDEX_CACHE = new WeakMap<Readonly<Record<string, SpriteRect>>, GemSpriteIndex>();

const LEADING_PREFIXES: readonly string[] = [
  "sorceress",
  "mercenary",
  "huntress",
  "marauder",
  "warrior",
  "templar",
  "duelist",
  "support",
  "ranger",
  "shadow",
  "brute",
  "druid",
  "witch",
  "monk",
  "merc",
  "icon",
];

const TRAILING_SUFFIXES: readonly string[] = [
  "supportgem",
  "weaponskill",
  "skillicon",
  "player",
  "skill",
  "icon",
  "gem",
];

const ROMAN_SUFFIX = /\s+(?:I|II|III|IV|V)$/u;

function normalizeToken(raw: string): string {
  return raw.toLowerCase().replaceAll(/[^a-z0-9]+/gu, "");
}

function stripRomanTier(raw: string): string {
  return raw.trim().replace(ROMAN_SUFFIX, "").trim();
}

function keyBasename(key: string): string {
  const segment = key.split("/").pop() ?? key;
  const stem = segment.replace(/\.(?:dds|png|jpg|webp)$/iu, "");
  return normalizeToken(stem);
}

function stripLeadingPrefix(token: string): string {
  for (const prefix of LEADING_PREFIXES) {
    if (token.startsWith(prefix) && token.length > prefix.length) {
      return token.slice(prefix.length);
    }
  }
  return token;
}

function stripTrailingSuffix(token: string): string {
  for (const suffix of TRAILING_SUFFIXES) {
    if (token.endsWith(suffix) && token.length > suffix.length) {
      return token.slice(SLICE_START, token.length - suffix.length);
    }
  }
  return token;
}

function stripAffixes(token: string): string {
  return stripTrailingSuffix(stripLeadingPrefix(token));
}

function isLegacyIconPath(key: string): boolean {
  const segment = key.split("/").pop() ?? key;
  return segment.toLowerCase().startsWith("icon");
}

function insertIndexEntry(target: MutableIndex, key: string, rect: SpriteRect): void {
  target.byLowerKey.set(key.toLowerCase(), rect);
  const normKey = normalizeToken(key);
  if (normKey !== "" && !target.byNormKey.has(normKey)) {
    target.byNormKey.set(normKey, rect);
  }
  const base = keyBasename(key);
  if (base !== "" && !target.byBasename.has(base)) {
    target.byBasename.set(base, rect);
  }
  const stem = stripAffixes(base);
  if (stem !== "" && (!target.byStem.has(stem) || !isLegacyIconPath(key))) {
    target.byStem.set(stem, rect);
  }
}

function buildIndex(entries: Readonly<Record<string, SpriteRect>>): GemSpriteIndex {
  const cached = INDEX_CACHE.get(entries);
  if (cached !== undefined) {
    return cached;
  }
  const index: MutableIndex = {
    byBasename: new Map(),
    byLowerKey: new Map(),
    byNormKey: new Map(),
    byStem: new Map(),
  };
  for (const [key, rect] of Object.entries(entries)) {
    insertIndexEntry(index, key, rect);
  }
  INDEX_CACHE.set(entries, index);
  return index;
}

function pushUnique(list: string[], value: string): void {
  if (value !== "" && !list.includes(value)) {
    list.push(value);
  }
}

function addNameVariants(tokens: string[], name: string): void {
  const norm = normalizeToken(name);
  pushUnique(tokens, norm);
  pushUnique(tokens, `${norm}player`);
  pushUnique(tokens, `support${norm}`);
  pushUnique(tokens, `support${norm}player`);
}

function candidateTokens(nameSpec: string, skillId?: string): readonly string[] {
  const tokens: string[] = [];
  if (skillId !== undefined && skillId !== "") {
    const normId = normalizeToken(skillId);
    pushUnique(tokens, normId);
    pushUnique(tokens, stripAffixes(normId));
  }
  addNameVariants(tokens, nameSpec);
  addNameVariants(tokens, stripRomanTier(nameSpec));
  return tokens;
}

function lookupInMap(
  map: ReadonlyMap<string, SpriteRect>,
  tokens: readonly string[],
): SpriteRect | undefined {
  for (const token of tokens) {
    const hit = map.get(token);
    if (hit !== undefined) {
      return hit;
    }
  }
  return undefined;
}

interface GemLookupQuery {
  readonly nameSpec: string;
  readonly skillId: string | undefined;
}

function directLookup(
  atlas: Readonly<Record<string, SpriteRect>>,
  index: GemSpriteIndex,
  query: GemLookupQuery,
): SpriteRect | undefined {
  if (query.skillId !== undefined) {
    const hit = atlas[query.skillId] ?? index.byLowerKey.get(query.skillId.toLowerCase());
    if (hit !== undefined) {
      return hit;
    }
  }
  return atlas[query.nameSpec] ?? index.byLowerKey.get(query.nameSpec.toLowerCase());
}

function resolveFromAtlas(
  atlas: Readonly<Record<string, SpriteRect>> | undefined,
  nameSpec: string,
  skillId?: string,
): SpriteRect | undefined {
  if (atlas === undefined) {
    return undefined;
  }
  const index = buildIndex(atlas);
  const direct = directLookup(atlas, index, { nameSpec, skillId });
  if (direct !== undefined) {
    return direct;
  }
  const tokens = candidateTokens(nameSpec, skillId);
  return (
    lookupInMap(index.byNormKey, tokens) ??
    lookupInMap(index.byBasename, tokens) ??
    lookupInMap(index.byStem, tokens)
  );
}

/** Resolves a PoE 2 gem icon `SpriteRect` by `skillId` or `nameSpec`. */
function resolveGemIcon(
  manifest: GameAssetManifest | undefined,
  nameSpec: string,
  skillId?: string,
): SpriteRect | undefined {
  return resolveFromAtlas(manifest?.gem_icons, nameSpec, skillId);
}

/** Resolves a PoE 2 gem hover background `SpriteRect` by `skillId` or `nameSpec`. */
function resolveGemBackground(
  manifest: GameAssetManifest | undefined,
  nameSpec: string,
  skillId?: string,
): SpriteRect | undefined {
  return resolveFromAtlas(manifest?.gem_backgrounds, nameSpec, skillId);
}

export { resolveGemBackground, resolveGemIcon };
