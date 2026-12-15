// The text of the item text dialog of upstream `ItemsTab` (`ItemsTabClass:EditDisplayItemText`).

import type { Rarity } from "./craft-item";
import { isRarity } from "./craft-item";

const ITEM_CLASS_HEADER = /^Item Class: .*\r?\n/u;
const RARITY_LINE = /^Rarity: (?<rarity>\w+)\r?\n/mu;
const DEFAULT_RARITY: Rarity = "RARE";

/** The rarity of the item text, or Rare when it has none. */
function rarityOf(raw: string): Rarity {
  const rarity = RARITY_LINE.exec(raw)?.groups?.["rarity"]?.toUpperCase() ?? "";
  if (isRarity(rarity)) {
    return rarity;
  }
  return DEFAULT_RARITY;
}

/**
 * The item text that the dialog shows: without an "Item Class:" header and its first "Rarity:"
 * line, as upstream `Item:BuildRaw` writes no header.
 */
function editedText(raw: string): string {
  return raw.replace(ITEM_CLASS_HEADER, "").replace(RARITY_LINE, "");
}

/**
 * The item text of the dialog: the text as it is when it starts with its rarity (after an "Item
 * Class:" line or not), else the text after a "Rarity:" line of the chosen rarity.
 */
function dialogItemText(text: string, rarity: Rarity): string {
  if (/^(?:Item Class: .*\n)?Rarity: /u.test(text)) {
    return text;
  }
  return `Rarity: ${rarity}\n${text}`;
}

export { dialogItemText, editedText, rarityOf };
