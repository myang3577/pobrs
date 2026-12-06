// Mock affix catalog mirrors Rust game data definitions with numeric levels and weights.

import type { AffixGroupOption, Game } from "../../types";

const POE1_GROUPS: readonly AffixGroupOption[] = [
  {
    affix_type: "prefix",
    display_label: "+(100-109) to maximum Life",
    group: "IncreasedLife",
    mod_tags: ["resource", "life"],
    source: "explicit",
    tiers: [
      {
        affix_name: "Athlete's",
        id: "IncreasedLife9",
        level: 84,
        lines: ["+(100-109) to maximum Life"],
        weight: 1000,
      },
      {
        affix_name: "Virile",
        id: "IncreasedLife8",
        level: 64,
        lines: ["+(70-79) to maximum Life"],
        weight: 1000,
      },
      {
        affix_name: "Hale",
        id: "IncreasedLife1",
        level: 1,
        lines: ["+(10-19) to maximum Life"],
        weight: 1000,
      },
    ],
  },
  {
    affix_type: "prefix",
    display_label: "+(130-160) to Armour",
    group: "IncreasedArmour",
    mod_tags: ["defences", "armour"],
    source: "explicit",
    tiers: [
      {
        affix_name: "Unassailable",
        id: "IncreasedArmour7",
        level: 84,
        lines: ["+(130-160) to Armour"],
        weight: 800,
      },
      {
        affix_name: "Fortified",
        id: "IncreasedArmour4",
        level: 46,
        lines: ["+(60-80) to Armour"],
        weight: 800,
      },
    ],
  },
  {
    affix_type: "prefix",
    display_label: "Adds (15-20) to (30-35) Physical Damage to Attacks",
    group: "AddedPhysicalDamage",
    mod_tags: ["damage", "physical", "attack"],
    source: "explicit",
    tiers: [
      {
        affix_name: "Flaring",
        id: "AddedPhysicalDamage8",
        level: 77,
        lines: ["Adds (15-20) to (30-35) Physical Damage to Attacks"],
        weight: 500,
      },
      {
        affix_name: "Tempered",
        id: "AddedPhysicalDamage5",
        level: 54,
        lines: ["Adds (9-12) to (18-22) Physical Damage to Attacks"],
        weight: 500,
      },
    ],
  },
  {
    affix_type: "prefix",
    display_label: "+(45-55) to maximum Life",
    group: "IncreasedLife",
    mod_tags: ["resource", "life"],
    source: "master",
    tiers: [
      {
        affix_name: "Upgraded",
        id: "MasterLife3",
        level: 50,
        lines: ["+(45-55) to maximum Life"],
        weight: 1,
      },
      {
        affix_name: "Sturdy",
        id: "MasterLife1",
        level: 10,
        lines: ["+(25-35) to maximum Life"],
        weight: 1,
      },
    ],
  },
  {
    affix_type: "suffix",
    display_label: "+(43-50) to Strength",
    group: "Strength",
    mod_tags: ["attribute"],
    source: "explicit",
    tiers: [
      {
        affix_name: "of the Titan",
        id: "Strength8",
        level: 84,
        lines: ["+(43-50) to Strength"],
        weight: 1000,
      },
      {
        affix_name: "of the Brute",
        id: "Strength4",
        level: 44,
        lines: ["+(23-27) to Strength"],
        weight: 1000,
      },
      {
        affix_name: "of the Wrestler",
        id: "Strength2",
        level: 11,
        lines: ["+(13-17) to Strength"],
        weight: 1000,
      },
    ],
  },
  {
    affix_type: "suffix",
    display_label: "+(46-48)% to Fire Resistance",
    group: "FireResistance",
    mod_tags: ["elemental", "fire", "resistance"],
    source: "explicit",
    tiers: [
      {
        affix_name: "of Tzteosh",
        id: "FireResist8",
        level: 84,
        lines: ["+(46-48)% to Fire Resistance"],
        weight: 1000,
      },
      {
        affix_name: "of the Volcano",
        id: "FireResist6",
        level: 60,
        lines: ["+(36-41)% to Fire Resistance"],
        weight: 1000,
      },
    ],
  },
  {
    affix_type: "suffix",
    display_label: "+(46-48)% to Cold Resistance",
    group: "ColdResistance",
    mod_tags: ["elemental", "cold", "resistance"],
    source: "explicit",
    tiers: [
      {
        affix_name: "of Haast",
        id: "ColdResist8",
        level: 84,
        lines: ["+(46-48)% to Cold Resistance"],
        weight: 1000,
      },
      {
        affix_name: "of the Ice",
        id: "ColdResist6",
        level: 60,
        lines: ["+(36-41)% to Cold Resistance"],
        weight: 1000,
      },
    ],
  },
  {
    affix_type: "suffix",
    display_label: "+(16-20)% to Fire and Chaos Resistances",
    group: "FireAndChaosResistance",
    mod_tags: ["elemental", "fire", "chaos", "resistance"],
    source: "master",
    tiers: [
      {
        affix_name: "of the Hearth",
        id: "MasterFireChaosRes",
        level: 68,
        lines: ["+(16-20)% to Fire and Chaos Resistances"],
        weight: 1,
      },
    ],
  },
];

const POE2_GROUPS: readonly AffixGroupOption[] = [
  {
    affix_type: "prefix",
    display_label: "+(110-129) to maximum Life",
    group: "IncreasedLife",
    mod_tags: ["resource", "life"],
    source: "explicit",
    tiers: [
      {
        affix_name: "Titan's",
        id: "Poe2Life7",
        level: 82,
        lines: ["+(110-129) to maximum Life"],
        weight: 1000,
      },
      {
        affix_name: "Stout",
        id: "Poe2Life3",
        level: 36,
        lines: ["+(40-49) to maximum Life"],
        weight: 1000,
      },
    ],
  },
  {
    affix_type: "prefix",
    display_label: "+(35-45) to Spirit",
    group: "Spirit",
    mod_tags: ["spirit"],
    source: "explicit",
    tiers: [
      {
        affix_name: "Soulful",
        id: "Poe2Spirit5",
        level: 75,
        lines: ["+(35-45) to Spirit"],
        weight: 400,
      },
    ],
  },
  {
    affix_type: "suffix",
    display_label: "+(41-45)% to Fire Resistance",
    group: "FireResistance",
    mod_tags: ["elemental", "fire", "resistance"],
    source: "explicit",
    tiers: [
      {
        affix_name: "of the Inferno",
        id: "Poe2FireRes6",
        level: 82,
        lines: ["+(41-45)% to Fire Resistance"],
        weight: 1000,
      },
      {
        affix_name: "of the Furnace",
        id: "Poe2FireRes2",
        level: 40,
        lines: ["+(20-25)% to Fire Resistance"],
        weight: 1000,
      },
    ],
  },
  {
    affix_type: "suffix",
    display_label: "+(30-35) to Strength",
    group: "Strength",
    mod_tags: ["attribute"],
    source: "explicit",
    tiers: [
      {
        affix_name: "of the Goliath",
        id: "Poe2Str6",
        level: 82,
        lines: ["+(30-35) to Strength"],
        weight: 1000,
      },
    ],
  },
];

const AFFIX_GROUPS_BY_GAME: Readonly<Record<Game, readonly AffixGroupOption[]>> = {
  poe1: POE1_GROUPS,
  poe2: POE2_GROUPS,
};

export { AFFIX_GROUPS_BY_GAME };
