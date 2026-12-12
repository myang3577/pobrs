// Mock affix crafts mirror the Rust commands, including their error text and null for no item text.
/* oxlint-disable unicorn/no-null */

import type {
  AffixGroupOption,
  AffixTierOption,
  ApplyAffixRequest,
  BuildItemView,
  BuildView,
  Game,
  ItemAffixPreviews,
} from "../../types";
import { analyzeExistingMods, isMagicOnlyBase, slotLimitsForItem } from "./affix-matching";
import { findItemOrThrow, updateMockItemCraft } from "./control-edits";
import { AFFIX_GROUPS_BY_GAME } from "./affix-catalog";
import { mockCrucibleText } from "./crucible";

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
  let next = promoteNormalItem(build, item);
  validateItemAffixApply(next, itemId, group);
  for (const line of tier.lines) {
    next = updateMockItemCraft(next, itemId, { add_mod: { tag, text: line } });
  }
  return next;
}

/** The slot of item `itemId` in the build, or null. */
function itemSlot(build: BuildView, itemId: number): string | null {
  return build.items.find((item) => item.id === itemId)?.slot ?? null;
}

/** The item text after each affix, and the slot of the item. */
function mockAffixPreviews(
  build: BuildView,
  itemId: number,
  affixIds: readonly string[],
): ItemAffixPreviews {
  const slot = itemSlot(build, itemId);
  const texts = affixIds.map((affixId) => {
    try {
      const next = mockApplyItemAffix(build, itemId, { affix_id: affixId });
      return findItemOrThrow(next, itemId).raw;
    } catch {
      return null;
    }
  });
  return { slot, texts };
}

/** The item text with each Crucible modifier of `modIds` on the first node, and its slot. */
function mockCrucibleModTexts(
  build: BuildView,
  itemId: number,
  modIds: readonly string[],
): ItemAffixPreviews {
  const texts = modIds.map((id) => {
    try {
      return mockCrucibleText(build, itemId, [id, "", "", "", ""]);
    } catch {
      return null;
    }
  });
  return { slot: itemSlot(build, itemId), texts };
}

export { mockAffixPreviews, mockApplyItemAffix, mockCrucibleModTexts };
