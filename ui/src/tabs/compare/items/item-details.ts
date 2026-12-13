// The lines that the expanded mode shows for an item (`DrawItemExpanded` of upstream).

import type { BuildView } from "../../../backend/types";
import type { ItemSide } from "./item-rows";

/** The base values and the modifier lines of an item. */
interface ItemDetails {
  /** Weapon, armour, or flask values, for example `Armour: 120`. */
  readonly properties: readonly string[];
  readonly mods: readonly string[];
  /** `Corrupted`, `Split`, and `Mirrored`. */
  readonly flags: readonly string[];
}

const FLAGS = new Set(["Corrupted", "Mirrored", "Split"]);
const SEPARATOR = "--------";
const METADATA = /^[A-Z][A-Za-z ]*:/u;
/** Rarities whose item text has a name line and a base line. */
const NAMED = new Set(["rare", "unique", "relic"]);
const NAMED_HEADER = 3;
const PLAIN_HEADER = 2;

/** The modifier lines of item text without the computed card: the lines after the header. */
function rawMods(side: ItemSide): readonly string[] {
  let header = PLAIN_HEADER;
  if (NAMED.has(side.rarity)) {
    header = NAMED_HEADER;
  }
  return side.raw
    .split("\n")
    .map((line) => line.trim())
    .slice(header)
    .filter((line) => line !== "" && line !== SEPARATOR && !METADATA.test(line))
    .filter((line) => !FLAGS.has(line));
}

function itemDetails(build: BuildView, side: ItemSide): ItemDetails {
  const flags = side.raw
    .split("\n")
    .map((line) => line.trim())
    .filter((line) => FLAGS.has(line));
  const card = build.item_cards[String(side.id)];
  if (card === undefined) {
    return { flags, mods: rawMods(side), properties: [] };
  }
  return {
    flags,
    mods: card.lines.filter((line) => !line.disabled).map((line) => line.text),
    properties: card.properties.map((property) => `${property.label}: ${property.value}`),
  };
}

export { itemDetails };
export type { ItemDetails };
