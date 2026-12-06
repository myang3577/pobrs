// Mock affix pools mirror Rust serialization (null for Option::None) and game data literals.
/* oxlint-disable eslint/max-lines, eslint/no-magic-numbers, unicorn/no-null */

import type {
  AffixGroupOption,
  AffixQuery,
  AffixTierOption,
  ApplyAffixRequest,
  BuildItemView,
  BuildView,
  Game,
  ItemAffixPool,
  TaggedModLine,
} from "../../types";
import { findItemOrThrow, updateMockItemCraft } from "./control-edits";
import { AFFIX_GROUPS_BY_GAME } from "./affix-catalog";

const DEFAULT_AFFIX_GROUP_LIMIT = 200;

function parseItemLevel(raw: string): number | null {
  for (const line of raw.split("\n")) {
    const trimmed = line.trim();
    if (trimmed.startsWith("Item Level:")) {
      const parsed = Math.trunc(Number(trimmed.slice("Item Level:".length).trim()));
      if (Number.isFinite(parsed) && parsed >= 0) {
        return parsed;
      }
    }
  }
  return null;
}

function isMagicOnlyBase(baseName: string): boolean {
  const lower = baseName.toLowerCase();
  return lower.includes("flask") || lower.includes("charm") || lower.includes("tincture");
}

function slotLimitsForItem(item: BuildItemView): readonly [number, number] {
  const rarity = item.craft_state.rarity.toUpperCase();
  if (rarity === "MAGIC") {
    return [1, 1];
  }
  if (rarity !== "RARE") {
    return [0, 0];
  }
  if (item.is_jewel) {
    return [2, 2];
  }
  if (isMagicOnlyBase(item.craft_state.base_name)) {
    return [1, 1];
  }
  return [3, 3];
}

function normalizeModPattern(line: string): string {
  return line
    .replaceAll(/\([+-]?\d+(?:\.\d+)?--?\d+(?:\.\d+)?\)/gu, "#")
    .replaceAll(/\d+(?:\.\d+)?/gu, "#")
    .toLowerCase()
    .trim();
}

function groupHasPattern(group: AffixGroupOption, target: string): boolean {
  return group.tiers.some((tier) =>
    tier.lines.some((candidate) => normalizeModPattern(candidate) === target),
  );
}

function findMatchingGroup(
  line: TaggedModLine,
  groups: readonly AffixGroupOption[],
): AffixGroupOption | undefined {
  const target = normalizeModPattern(line.text);
  const preferMaster = line.tag === "crafted";
  return (
    groups.find(
      (group) => (group.source === "master") === preferMaster && groupHasPattern(group, target),
    ) ?? groups.find((group) => groupHasPattern(group, target))
  );
}

function isAffixSlotMod(mod: TaggedModLine): boolean {
  return mod.tag === "explicit" || mod.tag === "crafted" || mod.tag === "fractured";
}

function collectMatchedGroups(
  mods: readonly TaggedModLine[],
  groups: readonly AffixGroupOption[],
): readonly AffixGroupOption[] {
  const seen = new Set<string>();
  const matchedList: AffixGroupOption[] = [];
  for (const mod of mods.filter((entry) => isAffixSlotMod(entry))) {
    const matched = findMatchingGroup(mod, groups);
    if (matched !== undefined && !seen.has(matched.group)) {
      seen.add(matched.group);
      matchedList.push(matched);
    }
  }
  return matchedList;
}

function analyzeExistingMods(
  mods: readonly TaggedModLine[],
  groups: readonly AffixGroupOption[],
): {
  readonly activeGroups: readonly string[];
  readonly prefixes: number;
  readonly suffixes: number;
} {
  const matched = collectMatchedGroups(mods, groups);
  const prefixes = matched.filter((group) => group.affix_type === "prefix").length;
  const suffixes = matched.filter((group) => group.affix_type === "suffix").length;
  return { activeGroups: matched.map((group) => group.group), prefixes, suffixes };
}

function tierMatchesSearch(
  group: AffixGroupOption,
  tier: AffixTierOption,
  needle: string,
): boolean {
  return (
    tier.affix_name.toLowerCase().includes(needle) ||
    group.group.toLowerCase().includes(needle) ||
    tier.lines.some((line) => line.toLowerCase().includes(needle)) ||
    group.mod_tags.some((tag) => tag.toLowerCase().includes(needle))
  );
}

function filterGroup(
  group: AffixGroupOption,
  query: AffixQuery,
  needle: string | undefined,
): AffixGroupOption | undefined {
  if (
    query.affix_type !== undefined &&
    query.affix_type !== null &&
    group.affix_type !== query.affix_type
  ) {
    return undefined;
  }
  if (query.source !== undefined && query.source !== null && group.source !== query.source) {
    return undefined;
  }
  const tiers = group.tiers.filter((tier) => {
    if (query.max_level !== undefined && query.max_level !== null && tier.level > query.max_level) {
      return false;
    }
    return needle === undefined || tierMatchesSearch(group, tier, needle);
  });
  if (tiers.length === 0) {
    return undefined;
  }
  return {
    ...group,
    display_label: tiers[0]?.lines.join(" / ") ?? group.display_label,
    tiers,
  };
}

function searchNeedleOf(search: string | null | undefined): string | undefined {
  const trimmed = search?.trim().toLowerCase();
  if (trimmed === undefined || trimmed === "") {
    return undefined;
  }
  return trimmed;
}

/** Deterministic mock implementation of `available_item_affixes`. */
function mockAvailableItemAffixes(
  build: BuildView,
  itemId: number,
  query: AffixQuery = {},
): ItemAffixPool {
  const item = findItemOrThrow(build, itemId);
  const catalog = AFFIX_GROUPS_BY_GAME[build.game];
  const { activeGroups, prefixes, suffixes } = analyzeExistingMods(item.craft_state.mods, catalog);
  const [maxPrefixes, maxSuffixes] = slotLimitsForItem(item);
  const needle = searchNeedleOf(query.search);
  const matched = catalog.flatMap((group) => {
    const filtered = filterGroup(group, query, needle);
    if (filtered === undefined) {
      return [];
    }
    return [filtered];
  });
  const limit = query.limit ?? DEFAULT_AFFIX_GROUP_LIMIT;
  return {
    active_groups: activeGroups,
    base_name: item.craft_state.base_name,
    groups: matched.slice(0, limit),
    item_id: itemId,
    item_level: parseItemLevel(item.raw),
    max_prefixes: maxPrefixes,
    max_suffixes: maxSuffixes,
    prefix_count: prefixes,
    suffix_count: suffixes,
    total_groups: matched.length,
    truncated: matched.length > limit,
  };
}

function resolveAffixTag(
  source: AffixGroupOption["source"],
  requested: string | null | undefined,
): string {
  if (requested === undefined || requested === null) {
    if (source === "master") {
      return "crafted";
    }
    return "explicit";
  }
  const lower = requested.trim().toLowerCase();
  if (lower === "explicit" || lower === "crafted" || lower === "fractured") {
    return lower;
  }
  throw new Error(`affix tag must be explicit, crafted, or fractured (got '${requested}')`);
}

function findAffixTier(
  game: Game,
  affixId: string,
): { readonly group: AffixGroupOption; readonly tier: AffixTierOption } {
  const needle = affixId.trim();
  for (const group of AFFIX_GROUPS_BY_GAME[game]) {
    const tier = group.tiers.find((entry) => entry.id === needle);
    if (tier !== undefined) {
      return { group, tier };
    }
  }
  throw new Error(`unknown affix '${needle}'`);
}

function promoteNormalItem(build: BuildView, item: BuildItemView): BuildView {
  if (item.craft_state.rarity.toUpperCase() !== "NORMAL") {
    return build;
  }
  if (isMagicOnlyBase(item.craft_state.base_name)) {
    return updateMockItemCraft(build, item.id, { rarity: "MAGIC" });
  }
  return updateMockItemCraft(build, item.id, {
    name: `Crafted ${item.craft_state.base_name}`,
    rarity: "RARE",
  });
}

function validateAffixSlotAndGroup(
  group: AffixGroupOption,
  existing: {
    readonly activeGroups: readonly string[];
    readonly prefixes: number;
    readonly suffixes: number;
  },
  limits: readonly [number, number],
): void {
  const [maxPrefixes, maxSuffixes] = limits;
  if (group.affix_type !== "prefix" && group.affix_type !== "suffix") {
    return;
  }
  if (existing.activeGroups.includes(group.group)) {
    throw new Error(`item already has an affix in group '${group.group}'`);
  }
  if (group.affix_type === "prefix" && existing.prefixes >= maxPrefixes) {
    throw new Error(`item already has ${existing.prefixes}/${maxPrefixes} prefixes`);
  }
  if (group.affix_type === "suffix" && existing.suffixes >= maxSuffixes) {
    throw new Error(`item already has ${existing.suffixes}/${maxSuffixes} suffixes`);
  }
}

function removeReplacedMod(
  build: BuildView,
  itemId: number,
  replaceIndex: number | null | undefined,
): BuildView {
  if (replaceIndex === undefined || replaceIndex === null) {
    return build;
  }
  return updateMockItemCraft(build, itemId, { remove_mod_index: replaceIndex });
}

function validateItemAffixApply(build: BuildView, itemId: number, group: AffixGroupOption): void {
  const updated = findItemOrThrow(build, itemId);
  const existing = analyzeExistingMods(updated.craft_state.mods, AFFIX_GROUPS_BY_GAME[build.game]);
  validateAffixSlotAndGroup(group, existing, slotLimitsForItem(updated));
}

/** Deterministic mock implementation of `apply_item_affix`. */
function mockApplyItemAffix(
  build: BuildView,
  itemId: number,
  request: ApplyAffixRequest,
): BuildView {
  const item = findItemOrThrow(build, itemId);
  const { group, tier } = findAffixTier(build.game, request.affix_id);
  const tag = resolveAffixTag(group.source, request.tag);
  let next = removeReplacedMod(promoteNormalItem(build, item), itemId, request.replace_mod_index);
  validateItemAffixApply(next, itemId, group);
  for (const line of tier.lines) {
    next = updateMockItemCraft(next, itemId, { add_mod: { tag, text: line } });
  }
  return next;
}

export { mockApplyItemAffix, mockAvailableItemAffixes };
export { mockClusterJewelAffixes, mockClusterJewelCatalog, mockCraftClusterJewel } from "./cluster";
