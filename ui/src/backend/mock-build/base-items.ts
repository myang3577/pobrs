// Demo fixtures mirror the JSON that the Rust commands return, including null and field order.
/* oxlint-disable eslint/no-magic-numbers, eslint/sort-keys, unicorn/no-null */

import type { BaseItemOption, Game } from "../types";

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
  Helmet: "Helmet",
  "One Handed Sword": "Weapon 1",
  Ring: "Ring 1",
  Shield: "Weapon 2",
  Staff: "Weapon 1",
};

function base(name: string, itemType: string, reqLevel: number): BaseItemOption {
  return {
    name,
    item_type: itemType,
    sub_type: null,
    req_level: reqLevel,
    default_slot: SLOT_OF_TYPE[itemType] ?? null,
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

export { mockBaseItems };
