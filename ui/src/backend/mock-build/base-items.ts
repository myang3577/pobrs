// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-magic-numbers, eslint/sort-keys, unicorn/no-null */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BaseItemOption, Game, RareItemOption, RuneOption, UniqueItemOption } from "../types";

/** Equipment slot of each item type. It mirrors the Rust mapping for the sample types. */
const SLOT_OF_TYPE: Readonly<Record<string, string>> = {
  Amulet: "Amulet",
  Belt: "Belt",
  Boots: "Boots",
  Bow: "Weapon 1",
  "Body Armour": "Body Armour",
  Charm: "Charm 1",
  Flask: "Flask 1",
  Focus: "Weapon 2",
  Gloves: "Gloves",
  Graft: "Graft 1",
  Helmet: "Helmet",
  "One Handed Sword": "Weapon 1",
  Ring: "Ring 1",
  Shield: "Weapon 2",
  Staff: "Weapon 1",
};

function base(name: string, itemType: string, reqLevel: number): BaseItemOption {
  return {
    name,
    label: name,
    base_type_id: null,
    item_type: itemType,
    sub_type: null,
    req_level: reqLevel,
    default_slot: SLOT_OF_TYPE[itemType] ?? null,
    lines: ["Implicits: 0"],
  };
}

const POE1_BASES: readonly BaseItemOption[] = [
  base("Astral Plate", "Body Armour", 62),
  base("Vaal Regalia", "Body Armour", 68),
  base("Hubris Circlet", "Helmet", 69),
  base("Titan Gauntlets", "Gloves", 68),
  base("Two-Toned Boots", "Boots", 68),
  base("Leather Belt", "Belt", 1),
  base("Onyx Amulet", "Amulet", 20),
  base("Steel Ring", "Ring", 1),
  base("Opal Ring", "Ring", 80),
  base("Imperial Bow", "Bow", 60),
  base("Rusted Sword", "One Handed Sword", 1),
  base("Titanium Spirit Shield", "Shield", 65),
  base("Divine Life Flask", "Flask", 50),
  base("Cobalt Jewel", "Jewel", 1),
  base("Aegis Tulgraft", "Graft", 1),
];

const POE2_BASES: readonly BaseItemOption[] = [
  base("Sleek Jacket", "Body Armour", 1),
  base("Vaal Cuirass", "Body Armour", 65),
  base("Sacrificial Mask", "Helmet", 65),
  base("Rawhide Gloves", "Gloves", 1),
  base("Stone Greaves", "Boots", 1),
  base("Fine Belt", "Belt", 1),
  base("Lapis Amulet", "Amulet", 1),
  base("Iron Ring", "Ring", 1),
  base("Crude Bow", "Bow", 1),
  base("Chiming Staff", "Staff", 1),
  base("Twig Focus", "Focus", 1),
  base("Stone Charm", "Charm", 1),
  base("Lesser Life Flask", "Flask", 1),
  base("Emerald", "Jewel", 1),
];

/** Sample base items, sorted like the Rust command: type, then required level, then name. */
function mockBaseItems(game: Game): readonly BaseItemOption[] {
  let bases = POE1_BASES;
  if (game === "poe2") {
    bases = POE2_BASES;
  }
  return bases.toSorted(
    (left, right) =>
      left.item_type.localeCompare(right.item_type) ||
      left.req_level - right.req_level ||
      left.name.localeCompare(right.name),
  );
}

interface UniqueSpec {
  readonly name: string;
  readonly base: string;
  readonly type: string;
  readonly league?: string;
  readonly level?: number;
  readonly source?: string;
}

function unique(spec: UniqueSpec, lines: readonly string[]): UniqueItemOption {
  return {
    name: spec.name,
    base_name: spec.base,
    base_lines: [],
    item_type: spec.type,
    default_slot: SLOT_OF_TYPE[spec.type] ?? null,
    raw: ["Rarity: UNIQUE", spec.name, spec.base, ...lines].join("\n"),
    league: spec.league ?? null,
    source: spec.source ?? null,
    req_level: spec.level ?? 0,
    req_str: 0,
    req_dex: 0,
    req_int: 0,
  };
}

const POE1_UNIQUES: readonly UniqueItemOption[] = [
  unique({ name: "Goldrim", base: "Leather Cap", type: "Helmet" }, [
    "+(30-50) to Evasion Rating",
    "+10% to Item Rarity",
    "+(30-40)% to all Elemental Resistances",
    "Reflects 4 Physical Damage to Melee Attackers",
  ]),
  unique({ name: "Mageblood", base: "Heavy Belt", type: "Belt" }, [
    "Implicits: 1",
    "(20-30)% increased Stun Duration on Enemies",
    "Magic Utility Flasks applied to you have (40-60)% increased Effect",
    "Magic Utility Flasks cannot be used",
  ]),
  unique({ name: "Headhunter", base: "Leather Belt", type: "Belt", level: 40 }, [
    "Implicits: 1",
    "+(25-40) to maximum Life",
    "+(40-55) to Strength",
    "+(40-55) to Dexterity",
    "When you Kill a Rare monster, you gain its Modifiers for 20 seconds",
  ]),
  unique({ name: "Astramentis", base: "Stellar Amulet", type: "Amulet" }, [
    "Implicits: 1",
    "+(80-100) to all Attributes",
    "(8-12)% increased Mana Regeneration Rate",
    "-4 to Strength",
  ]),
  unique({ name: "Kalandra's Touch", base: "Ring", type: "Ring" }, [
    "Implicits: 0",
    "Reflects your other Ring",
  ]),
  unique(
    { name: "Tabula Rasa", base: "Simple Robe", type: "Body Armour", source: "Vendor Recipe" },
    ["Implicits: 0", "Has 6 White Sockets"],
  ),
  unique({ name: "Brutal Restraint", base: "Timeless Jewel", type: "Jewel", league: "Legion" }, [
    "Limited to: 1",
    "Commanded leadership over (10000-18000) warriors under Asenath",
  ]),
];

const POE2_UNIQUES: readonly UniqueItemOption[] = [
  unique({ name: "Goldrim", base: "Felt Cap", type: "Helmet" }, [
    "+(30-50) to Evasion Rating",
    "10% increased Rarity of Items found",
    "+(25-35)% to all Elemental Resistances",
  ]),
  unique({ name: "Ingenuity", base: "Heavy Belt", type: "Belt" }, [
    "Implicits: 1",
    "(20-30)% increased Stun Threshold",
    "+(20-30) to Intelligence",
    "(20-30)% increased Rarity of Items found",
  ]),
  unique({ name: "Mageblood", base: "Utility Belt", type: "Belt" }, [
    "Implicits: 1",
    "Charms applied to you have (40-60)% increased Effect",
  ]),
  unique({ name: "Headhunter", base: "Heavy Belt", type: "Belt" }, [
    "Implicits: 0",
    "+(20-30) to Strength",
    "+(20-30) to Dexterity",
    "When you Kill a Rare monster, you gain its Modifiers for 20 seconds",
  ]),
  unique({ name: "Astramentis", base: "Stellar Amulet", type: "Amulet" }, [
    "Implicits: 1",
    "+(10-16) to all Attributes",
  ]),
  unique({ name: "Kalandra's Touch", base: "Ring", type: "Ring" }, [
    "Implicits: 0",
    "Reflects your other Ring",
  ]),
  unique({ name: "Atziri's Foible", base: "Mana Flask", type: "Flask" }, [
    "Implicits: 0",
    "Recover (50-60)% of maximum Mana",
  ]),
];

/** Sample uniques, sorted like the Rust command: name, then base name. */
function mockUniques(game: Game): readonly UniqueItemOption[] {
  let uniques = POE1_UNIQUES;
  if (game === "poe2") {
    uniques = POE2_UNIQUES;
  }
  return uniques.toSorted(
    (left, right) =>
      left.name.localeCompare(right.name) || left.base_name.localeCompare(right.base_name),
  );
}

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

export { mockBaseItems, mockRares, mockRunes, mockUniques, mockViscera };
