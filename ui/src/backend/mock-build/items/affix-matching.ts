// Matches of item modifiers to affix groups, and the affix slots of a mock item.
/* oxlint-disable eslint/no-magic-numbers */

// The slots mirror the Rust payload, whose empty slot has a null affix.
/* oxlint-disable unicorn/no-null */

import type { AffixGroupOption, BuildItemView, ItemAffixSlot, TaggedModLine } from "../../types";

const DEFAULT_ROLL = 0.5;
/** A `Prefix:` or `Suffix:` line of a crafted item, as the backend writes it. */
const SLOT_LINE = /^(?<label>Prefix|Suffix): (?:\{range:(?<range>[\d.]+)\})?(?<id>\S+)$/u;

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

/** The prefix and the suffix slots of a crafted item of `rarity`. */
function slotsPerType(rarity: string, isJewel: boolean): number {
  if (rarity === "MAGIC") {
    return 1;
  }
  if (rarity !== "RARE") {
    return 0;
  }
  if (isJewel) {
    return 2;
  }
  return 3;
}

function slotType(label: string | undefined): ItemAffixSlot["affix_type"] {
  if (label === "Prefix") {
    return "prefix";
  }
  return "suffix";
}

/** The slot of a `Prefix:` or `Suffix:` line, if `line` is one. */
function parseSlotLine(line: string): ItemAffixSlot | undefined {
  const groups = SLOT_LINE.exec(line)?.groups;
  if (groups === undefined) {
    return undefined;
  }
  const slot: ItemAffixSlot = {
    affix_id: null,
    affix_type: slotType(groups["label"]),
    range: Number(groups["range"] ?? DEFAULT_ROLL),
  };
  const id = groups["id"] ?? "None";
  if (id === "None") {
    return slot;
  }
  return { ...slot, affix_id: id };
}

/** The `perType` slots of `affixType`: the slots of `lines`, then empty slots. */
function slotsOfType(
  lines: readonly ItemAffixSlot[],
  affixType: ItemAffixSlot["affix_type"],
  perType: number,
): readonly ItemAffixSlot[] {
  const slots = lines.filter((slot) => slot.affix_type === affixType).slice(0, perType);
  for (let index = slots.length; index < perType; index += 1) {
    slots.push({ affix_id: null, affix_type: affixType, range: DEFAULT_ROLL });
  }
  return slots;
}

/** The affix slots of a crafted magic or rare item. Empty for other items. */
function parseMockAffixSlots(
  body: readonly string[],
  rarity: string,
  isJewel: boolean,
): readonly ItemAffixSlot[] {
  const perType = slotsPerType(rarity, isJewel);
  if (!body.includes("Crafted: true") || perType === 0) {
    return [];
  }
  const lines = body.flatMap((line) => parseSlotLine(line) ?? []);
  return [...slotsOfType(lines, "prefix", perType), ...slotsOfType(lines, "suffix", perType)];
}

const SLOT_LABELS: Readonly<Record<ItemAffixSlot["affix_type"], string>> = {
  prefix: "Prefix:",
  suffix: "Suffix:",
};

function slotLine(slot: ItemAffixSlot): string {
  const label = SLOT_LABELS[slot.affix_type];
  if (slot.affix_id === null) {
    return `${label} None`;
  }
  return `${label} {range:${String(slot.range)}}${slot.affix_id}`;
}

/** The lines that save the affix slots of a crafted item. */
function affixSlotLines(slots: readonly ItemAffixSlot[]): readonly string[] {
  if (slots.length === 0) {
    return [];
  }
  return ["Crafted: true", ...slots.map((slot) => slotLine(slot))];
}

export {
  affixSlotLines,
  analyzeExistingMods,
  isMagicOnlyBase,
  parseMockAffixSlots,
  slotLimitsForItem,
};
