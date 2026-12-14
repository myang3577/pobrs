// Mock affix crafts mirror the Rust commands, including their error text and null for no item text.
/* oxlint-disable unicorn/no-null */

import type {
  AffixGroupOption,
  AffixSlotPatch,
  AffixTierOption,
  ApplyAffixRequest,
  BuildItemView,
  BuildView,
  Game,
  ItemAffixPreviews,
  ItemAffixSlot,
} from "../../types";
import { analyzeExistingMods, isMagicOnlyBase, slotLimitsForItem } from "./affix-matching";
import {
  buildCraftedRaw,
  findItemOrThrow,
  updateMockItemCraft,
  updateRawById,
} from "./control-edits";
import { AFFIX_GROUPS_BY_GAME } from "./affix-catalog";
import { mockCrucibleText } from "./dialogs/crucible";

const NOT_FOUND = -1;
const ONE = 1;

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
  if (["explicit", "crafted", "fractured", "custom"].includes(lower)) {
    return lower;
  }
  throw new Error(`affix tag must be explicit, crafted, fractured, or custom (got '${requested}')`);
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
  // A custom modifier takes no affix slot.
  if (tag !== "custom") {
    validateItemAffixApply(next, itemId, group);
  }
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
      // Upstream compares an affix even when the item has no free slot for it.
      const next = mockApplyItemAffix(build, itemId, { affix_id: affixId, tag: "custom" });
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

/** The mod lines without one copy of each of `lines`. */
function withoutLines(
  mods: BuildItemView["craft_state"]["mods"],
  lines: readonly string[],
): BuildItemView["craft_state"]["mods"] {
  const rest = [...mods];
  for (const line of lines) {
    const index = rest.findIndex((mod) => mod.text === line);
    if (index !== NOT_FOUND) {
      rest.splice(index, ONE);
    }
  }
  return rest;
}

/** The tier of affix `id`, or `undefined` for an empty slot. */
function slotTier(game: Game, id: string | null): ReturnType<typeof findAffixTier> | undefined {
  if (id === null) {
    return undefined;
  }
  return findAffixTier(game, id);
}

/** Fails unless slot `index` can take `next`: a group of its type that no other slot has. */
function validateSlotAffix(
  game: Game,
  slots: readonly ItemAffixSlot[],
  {
    index,
    next,
  }: { readonly index: number; readonly next: ReturnType<typeof findAffixTier> | undefined },
): void {
  if (next === undefined) {
    return;
  }
  const taken = slots.some(
    (other, position) =>
      position !== index && slotTier(game, other.affix_id)?.group.group === next.group.group,
  );
  if (next.group.affix_type !== slots[index]?.affix_type || taken) {
    throw new Error(`affix '${next.tier.id}' cannot be in this slot`);
  }
}

/** Deterministic mock implementation of `set_item_affix_slot`. */
function mockSetItemAffixSlot(build: BuildView, itemId: number, patch: AffixSlotPatch): BuildView {
  const { craft_state: craftState } = findItemOrThrow(build, itemId);
  const slot = craftState.affix_slots[patch.slot];
  if (slot === undefined) {
    throw new Error(`the item has no affix slot ${String(patch.slot)}`);
  }
  const next = slotTier(build.game, patch.affix_id);
  validateSlotAffix(build.game, craftState.affix_slots, { index: patch.slot, next });
  const mods = [
    ...withoutLines(craftState.mods, slotTier(build.game, slot.affix_id)?.tier.lines ?? []),
    ...(next?.tier.lines ?? []).map((text) => ({ tag: "explicit", text })),
  ];
  const { affix_id: affixId, range } = patch;
  const affixSlots = craftState.affix_slots.with(patch.slot, { ...slot, affix_id: affixId, range });
  return updateRawById(
    build,
    itemId,
    buildCraftedRaw({ ...craftState, affix_slots: affixSlots, mods }),
  );
}

export { mockAffixPreviews, mockApplyItemAffix, mockCrucibleModTexts, mockSetItemAffixSlot };
