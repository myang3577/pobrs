// 1-based tier display numbering reads clearer as a numeric literal.
/* oxlint-disable eslint/no-magic-numbers */

import type {
  AffixSource,
  AffixTierOption,
  AffixType,
  Game,
  ItemCraftState,
} from "../../../../../backend/types";

const SOURCE_LABELS: Readonly<Record<AffixSource, string>> = {
  abyss_jewel: "Abyss Jewel",
  charm: "Charm",
  cluster_jewel: "Cluster Jewel",
  explicit: "Explicit",
  flask: "Flask",
  jewel: "Jewel",
  master: "Bench Craft",
};

const FALLBACK_SOURCES: Readonly<Record<Game, readonly AffixSource[]>> = {
  poe1: ["explicit", "master"],
  poe2: ["explicit"],
};

function affixSourceLabel(source: AffixSource): string {
  return SOURCE_LABELS[source];
}

function affixSlotLabel(affixType: AffixType): string {
  if (affixType === "suffix") {
    return "Suffix";
  }
  return "Prefix";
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
  const rarity = craftState.rarity.toUpperCase();
  if (rarity === "UNIQUE" || rarity === "RELIC") {
    return "Affix pool crafting is unavailable on Unique items.";
  }
  if (craftState.mirrored) {
    return "Affix pool crafting is unavailable on Mirrored items.";
  }
  if (craftState.corrupted || craftState.twice_corrupted) {
    return "Affix pool crafting is unavailable on Corrupted items.";
  }
  return undefined;
}

export {
  FALLBACK_SOURCES,
  affixCraftLockReason,
  affixSlotLabel,
  affixSourceLabel,
  formatTierLabel,
};
