// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.

import type { Game, RareItemOption, RuneOption } from "../../types";

const MOCK_RARES: readonly RareItemOption[] = [
  {
    base_name: "Leather Belt",
    default_slot: "Belt",
    item_type: "Belt",
    name: "Life Belt",
    raw: "Rarity: RARE\nLife Belt\nLeather Belt\nImplicits: 0\n+60 to maximum Life",
  },
];

/** Sample templates of rare items. */
function mockRares(): readonly RareItemOption[] {
  return MOCK_RARES;
}

const MOCK_VISCERA: readonly RareItemOption[] = [
  {
    base_name: "Scorched Arm",
    default_slot: "Arm",
    item_type: "Viscera",
    name: "Lesser Scorched Arm",
    raw: "Rarity: NORMAL\nScorched Arm\nImplicits: 1\n(10-15)% chance to Ignite",
  },
  {
    base_name: "Severed Rhoa Head",
    default_slot: "Head",
    item_type: "Viscera",
    name: "Lesser Severed Rhoa Head",
    raw: "Rarity: NORMAL\nSevered Rhoa Head\nImplicits: 1\n(10-15)% increased Chaos Damage",
  },
];

/** Sample PoE 1 Viscera items. Empty for PoE 2. */
function mockViscera(game: Game): readonly RareItemOption[] {
  if (game !== "poe1") {
    return [];
  }
  return MOCK_VISCERA;
}

const POE2_RUNES: readonly RuneOption[] = [
  {
    name: "Desert Rune",
    slots: [
      { bonded: [], kind: "Rune", lines: ["+12% to Fire Resistance"], slot: "armour" },
      { bonded: [], kind: "Rune", lines: ["Adds 7 to 11 Fire Damage"], slot: "weapon" },
    ],
  },
  {
    name: "Iron Rune",
    slots: [
      {
        bonded: [],
        kind: "Rune",
        lines: ["20% increased Armour, Evasion and Energy Shield"],
        slot: "armour",
      },
      { bonded: [], kind: "Rune", lines: ["20% increased Physical Damage"], slot: "weapon" },
    ],
  },
  {
    name: "Soul Core of Azcapa",
    slots: [
      {
        bonded: [],
        kind: "SoulCore",
        lines: ["10% increased Rarity of Items found"],
        slot: "armour",
      },
      { bonded: [], kind: "SoulCore", lines: ["+15 to Spirit"], slot: "weapon" },
    ],
  },
  {
    name: "Storm Rune",
    slots: [
      { bonded: [], kind: "Rune", lines: ["+12% to Lightning Resistance"], slot: "armour" },
      { bonded: [], kind: "Rune", lines: ["Adds 1 to 20 Lightning Damage"], slot: "weapon" },
    ],
  },
];

/** Sample `PoE` 2 rune catalog for mock mode; empty for `PoE` 1. */
function mockRunes(game: Game): readonly RuneOption[] {
  if (game !== "poe2") {
    return [];
  }
  return POE2_RUNES;
}

export { mockRares, mockRunes, mockViscera };
