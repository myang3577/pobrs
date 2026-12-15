// Mock affix pools mirror Rust serialization (null for Option::None) and game data literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type {
  AffixGroupOption,
  AffixQuery,
  AffixTierOption,
  BuildView,
  ItemAffixPool,
} from "../../types";
import { analyzeExistingMods, slotLimitsForItem } from "./affix-matching";
import { AFFIX_GROUPS_BY_GAME } from "./affix-catalog";
import { findItemOrThrow } from "./control-edits";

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
  const tiers = group.tiers.filter(
    (tier) => needle === undefined || tierMatchesSearch(group, tier, needle),
  );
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
  const limit = DEFAULT_AFFIX_GROUP_LIMIT;
  return {
    active_groups: activeGroups,
    base_name: item.craft_state.base_name,
    groups: matched.slice(0, limit),
    item_id: itemId,
    item_level: parseItemLevel(item.raw),
    max_prefixes: maxPrefixes,
    max_suffixes: maxSuffixes,
    prefix_count: prefixes,
    sources: [...new Set(catalog.map((group) => group.source))],
    suffix_count: suffixes,
    total_groups: matched.length,
    truncated: matched.length > limit,
  };
}

export { mockAvailableItemAffixes };
export {
  mockAffixPreviews,
  mockApplyItemAffix,
  mockCrucibleModTexts,
  mockSetItemAffixSlot,
} from "./affix-apply";
export { mockCrucibleNodes, mockCrucibleText } from "./dialogs/crucible";
export {
  mockCorruptItemText,
  mockCorruptModPreviews,
  mockItemCorruptOptions,
} from "./dialogs/corrupt";
export { mockEnchantItemText, mockEnchantPreviews, mockItemEnchantments } from "./dialogs/enchant";
export {
  mockAddImplicitText,
  mockImplicitModPreviews,
  mockItemImplicitOptions,
} from "./dialogs/implicit";
