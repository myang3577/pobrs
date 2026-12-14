// The new item of the "Craft Item" dialog of upstream `ItemsTab` (`ItemsTabClass:CraftItem`).

import type { BaseItemOption } from "../../../../backend/types";

/** The rarities of upstream `rarityDropList`. */
const RARITIES = ["NORMAL", "MAGIC", "RARE", "UNIQUE", "RELIC"] as const;

type Rarity = (typeof RARITIES)[number];

/** The choices of the Craft Item dialog, which it keeps for the next item, as upstream does. */
interface CraftChoice {
  readonly rarity: Rarity;
  readonly name: string;
  readonly type: string;
  readonly base: string;
}

const DEFAULT_CRAFT_CHOICE: CraftChoice = { base: "", name: "", rarity: "RARE", type: "" };

const RARITY_LABELS: Readonly<Record<Rarity, string>> = {
  MAGIC: "Magic",
  NORMAL: "Normal",
  RARE: "Rare",
  RELIC: "Relic",
  UNIQUE: "Unique",
};

/** Types whose new items have no quality. */
const NO_QUALITY_TYPES: ReadonlySet<string> = new Set([
  "Amulet",
  "Belt",
  "Graft",
  "Jewel",
  "Quiver",
  "Ring",
]);

/** Types that are at most magic. */
const MAGIC_TYPES: ReadonlySet<string> = new Set(["Flask", "Tincture"]);

function isRarity(value: string): value is Rarity {
  return RARITIES.some((rarity) => rarity === value);
}

/** The type of the base in the Type list: its item type and its sub type, if any. */
function baseTypeOf(base: BaseItemOption): string {
  if (base.sub_type === null) {
    return base.item_type;
  }
  return `${base.item_type}: ${base.sub_type}`;
}

/** The sorted entries of the Type list. */
function baseTypesOf(bases: readonly BaseItemOption[]): readonly string[] {
  return [...new Set(bases.map((base) => baseTypeOf(base)))].toSorted();
}

/** The bases of the type, the highest level requirement first, as upstream sorts them. */
function basesOfType(bases: readonly BaseItemOption[], type: string): readonly BaseItemOption[] {
  return bases
    .filter((base) => baseTypeOf(base) === type)
    .toSorted(
      (left, right) => right.req_level - left.req_level || left.label.localeCompare(right.label),
    );
}

/** The rarity of a new item of the base: flasks, tinctures, and charms are at most magic. */
function craftedRarity(base: BaseItemOption, rarity: Rarity): Rarity {
  if (base.item_type === "Viscera") {
    return "NORMAL";
  }
  const magicOnly = MAGIC_TYPES.has(base.item_type) || base.sub_type === "Charm";
  if (magicOnly && rarity === "RARE") {
    return "MAGIC";
  }
  return rarity;
}

/** Whether a new item of the rarity has a name line. */
function hasTitle(rarity: Rarity): boolean {
  return rarity === "RARE" || rarity === "UNIQUE" || rarity === "RELIC";
}

/** The name line of a rare, unique, or relic item: its name, or "New Item" for no name. */
function titleLines(rarity: Rarity, name: string): readonly string[] {
  if (!hasTitle(rarity)) {
    return [];
  }
  const trimmed = name.trim();
  if (trimmed === "") {
    return ["New Item"];
  }
  return [trimmed];
}

/** The lines after the base name: the base id of a shared name, and the quality. */
function baseLines(base: BaseItemOption): readonly string[] {
  const lines: string[] = [];
  if (base.base_type_id !== null) {
    lines.push(`Base Type Id: ${base.base_type_id}`);
  }
  // Upstream normalises the quality of a new weapon, armour, or flask to 20.
  if (!NO_QUALITY_TYPES.has(base.item_type)) {
    lines.push("Quality: 20");
  }
  return lines;
}

/** Upstream crafts a new magic or rare item from its affix drop-downs. */
function craftedLines(rarity: Rarity): readonly string[] {
  if (rarity === "MAGIC" || rarity === "RARE") {
    return ["Crafted: true"];
  }
  return [];
}

/**
 * The item text of a new item of the base: its rarity, name ("New Item" when empty), base, quality,
 * the crafted flag of a magic or rare item, and implicit modifiers.
 */
function craftedItemText(base: BaseItemOption, rarity: Rarity, name: string): string {
  const shown = craftedRarity(base, rarity);
  return [
    `Rarity: ${shown}`,
    ...titleLines(shown, name),
    base.name,
    ...baseLines(base),
    ...craftedLines(shown),
    ...base.lines,
  ].join("\n");
}

/** Whether upstream opens the text of the new item for an edit: for a unique or a relic. */
function needsTextEdit(base: BaseItemOption, rarity: Rarity): boolean {
  const shown = craftedRarity(base, rarity);
  return shown === "UNIQUE" || shown === "RELIC";
}

export {
  DEFAULT_CRAFT_CHOICE,
  RARITIES,
  RARITY_LABELS,
  basesOfType,
  baseTypesOf,
  craftedItemText,
  hasTitle,
  isRarity,
  needsTextEdit,
};
export type { CraftChoice, Rarity };
