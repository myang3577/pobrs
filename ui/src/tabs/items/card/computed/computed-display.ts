// Replaces the parsed values of an item card with the values that the backend computes.

// Parsed items are read-only data; the rule still flags them.

import type { ItemCardContent, ItemCardLine } from "../../../../backend/types";
import type { ItemDisplay, ItemMod, ItemProperty } from "../item-display";

/** Item text properties that the backend computes. */
const COMPUTED_LABELS: ReadonlySet<string> = new Set([
  "Armour",
  "Attacks per Second",
  "Block",
  "Chance to Block",
  "Chaos Damage",
  "Critical Strike Chance",
  "Elemental Damage",
  "Energy Shield",
  "Evasion",
  "Evasion Rating",
  "Physical Damage",
  "Spirit",
  "Ward",
  "Weapon Range",
]);
const NONE = 0;

function toMod(line: ItemCardLine, ranges: boolean): ItemMod {
  const { disabled, kind, source, supported } = line;
  const texts = { rangeText: line.range_text, rolledText: line.text };
  if (ranges) {
    return { disabled, kind, source, supported, ...texts, text: line.range_text };
  }
  return { disabled, kind, source, supported, ...texts, text: line.text };
}

function shownProperties(display: ItemDisplay, card: ItemCardContent): readonly ItemProperty[] {
  if (card.properties.length === NONE) {
    return display.properties;
  }
  const own = display.properties.filter(({ label }) => !COMPUTED_LABELS.has(label));
  return [
    ...own.filter(({ label }) => label === "Quality"),
    ...card.properties,
    ...own.filter(({ label }) => label !== "Quality"),
  ];
}

/** `display` with the computed values of `card`. `ranges` keeps the ranges of the modifiers. */
function withComputedCard(
  display: ItemDisplay,
  card: ItemCardContent | undefined,
  ranges: boolean,
): ItemDisplay {
  if (card === undefined) {
    return display;
  }
  function section(name: ItemCardLine["section"]): readonly ItemMod[] {
    return (card?.lines ?? [])
      .filter((line) => line.section === name)
      .map((line) => toMod(line, ranges));
  }
  return {
    ...display,
    enchants: section("enchant"),
    explicits: section("explicit"),
    implicits: section("implicit"),
    properties: shownProperties(display, card),
    requirements: card.requirements,
    usage: card.usage,
  };
}

export { withComputedCard };
