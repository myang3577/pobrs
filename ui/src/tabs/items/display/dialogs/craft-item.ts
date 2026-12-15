// The new item of the "Craft Item" dialog of upstream `ItemsTab` (`ItemsTabClass:CraftItem`).

import type { BaseItemOption, Game } from "../../../../backend/types";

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

/** Types of each game whose rare items become magic. */
const MAGIC_TYPES: Readonly<Record<Game, ReadonlySet<string>>> = {
  poe1: new Set(["Flask", "Tincture"]),
  poe2: new Set(["Charm", "Flask", "Prospero's Coin"]),
};

/** The type of each game whose new items are always normal. */
const NORMAL_TYPES: Readonly<Record<Game, string>> = {
  poe1: "Viscera",
  poe2: "Transcendent Limb",
};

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

/**
 * The rarity of a new item of the base in the game: a rare flask, tincture (`PoE` 1), charm, or
 * Prospero's Coin (`PoE` 2) is magic, and a viscera (`PoE` 1) or transcendent limb (`PoE` 2) is
 * normal.
 */
function craftedRarity(game: Game, base: BaseItemOption, rarity: Rarity): Rarity {
  if (base.item_type === NORMAL_TYPES[game]) {
    return "NORMAL";
  }
  const charmJewel = base.item_type === "Jewel" && base.sub_type === "Charm";
  const magicOnly = MAGIC_TYPES[game].has(base.item_type) || charmJewel;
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

/** The base id line of a base that shares its name with another base. */
function baseIdLines(base: BaseItemOption): readonly string[] {
  if (base.base_type_id === null) {
    return [];
  }
  return [`Base Type Id: ${base.base_type_id}`];
}

/** Upstream crafts a new magic or rare item from its affix drop-downs. */
function craftedLines(rarity: Rarity): readonly string[] {
  if (rarity === "MAGIC" || rarity === "RARE") {
    return ["Crafted: true"];
  }
  return [];
}

/**
 * The item text of a new item of the base in the game with the chosen rarity and name: its rarity,
 * name ("New Item" when empty), base, the crafted flag of a magic or rare item, and the lines of
 * the base (quality, sockets, and implicit modifiers).
 */
function craftedItemText(
  game: Game,
  base: BaseItemOption,
  choice: Pick<CraftChoice, "name" | "rarity">,
): string {
  const shown = craftedRarity(game, base, choice.rarity);
  return [
    `Rarity: ${shown}`,
    ...titleLines(shown, choice.name),
    base.name,
    ...baseIdLines(base),
    ...craftedLines(shown),
    ...base.lines,
  ].join("\n");
}

/** Whether upstream opens the text of the new item for an edit: for a unique or a relic. */
function needsTextEdit(game: Game, base: BaseItemOption, rarity: Rarity): boolean {
  const shown = craftedRarity(game, base, rarity);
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
