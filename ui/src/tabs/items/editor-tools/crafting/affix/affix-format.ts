// 1-based tier display numbering reads clearer as a numeric literal.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  AffixSource,
  AffixTierOption,
  AffixType,
  ItemCraftState,
} from "../../../../../backend/types";

const SOURCE_LABELS: Readonly<Record<AffixSource, string>> = {
  abyss_jewel: "Abyss Jewel",
  beastcraft: "Beastcraft",
  charm: "Charm",
  cluster_jewel: "Cluster Jewel",
  corrupted: "Corruption",
  delve: "Delve",
  desecrated: "Desecrated",
  eldritch: "Eldritch Implicit",
  emotion: "Liquid Emotion",
  enchantment: "Enchantment",
  essence: "Essence",
  explicit: "Explicit",
  flask: "Flask",
  fossil: "Fossil",
  glimpse_of_chaos: "Glimpse of Chaos",
  graft: "Graft",
  incursion: "Incursion",
  jewel: "Jewel",
  master: "Bench Craft",
  necropolis: "Necropolis",
  prosperos_coin: "Prospero's Coin",
  rune_influenced: "Rune-Influenced",
  scourge: "Scourge",
  synthesis: "Synthesis Implicit",
  tincture: "Tincture",
  veiled: "Veiled",
};

const TYPE_LABELS: Readonly<Record<AffixType, string>> = {
  corrupted: "Corrupted",
  eater: "Eater of Worlds",
  enchant: "Enchant",
  exarch: "Searing Exarch",
  implicit: "Implicit",
  prefix: "Prefix",
  scourge_downside: "Scourge Downside",
  scourge_upside: "Scourge Upside",
  suffix: "Suffix",
  synthesis: "Synthesis",
};

/** Sources of implicit modifiers and enchantments, which cannot be fractured. */
const IMPLICIT_SOURCES: ReadonlySet<AffixSource> = new Set([
  "corrupted",
  "eldritch",
  "enchantment",
  "glimpse_of_chaos",
  "scourge",
  "synthesis",
]);

function canFracture(source: AffixSource): boolean {
  return source !== "master" && !IMPLICIT_SOURCES.has(source);
}

function affixSourceLabel(source: AffixSource): string {
  return SOURCE_LABELS[source];
}

function affixSlotLabel(affixType: AffixType): string {
  return TYPE_LABELS[affixType];
}

function formatTierLabel(tier: AffixTierOption, index: number): string {
  const trimmedName = tier.affix_name.trim();
  const joinedLines = tier.lines.join(" / ");
  if (trimmedName === "") {
    return `T${index + 1} (iLvl ${tier.level}) · ${joinedLines}`;
  }
  return `T${index + 1} (iLvl ${tier.level}) · ${trimmedName} · ${joinedLines}`;
}

/** Returns a user-facing reason when structured affix crafting does not apply to an item. */
function affixCraftLockReason(craftState: ItemCraftState, loaded: boolean): string | undefined {
  if (!loaded) {
    return "Load game data to browse item affixes.";
  }
  if (craftState.mirrored) {
    return "Affix pool crafting is unavailable on Mirrored items.";
  }
  return undefined;
}

export { canFracture, affixCraftLockReason, affixSlotLabel, affixSourceLabel, formatTierLabel };
