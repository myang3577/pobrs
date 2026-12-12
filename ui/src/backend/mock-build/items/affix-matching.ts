// Matches of item modifiers to affix groups, and the affix slots of a mock item.
/* oxlint-disable eslint/no-magic-numbers */

import type { AffixGroupOption, BuildItemView, TaggedModLine } from "../../types";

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

export { analyzeExistingMods, isMagicOnlyBase, slotLimitsForItem };
