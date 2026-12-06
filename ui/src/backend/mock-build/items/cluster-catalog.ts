// Mock cluster jewel catalog mirrors Rust game data definitions with numeric ranges and weights.

import type {
  AffixGroupOption,
  AffixTierOption,
  ClusterJewelCatalog,
  ClusterJewelSkillDef,
} from "../../types";

function skillDef(id: string, name: string, stats: readonly string[]): ClusterJewelSkillDef {
  return {
    enchant: stats.map((line) => `Added Small Passive Skills grant: ${line}`),
    id,
    name,
    stats,
    tag: id,
  };
}

function tierDef(input: {
  readonly affix_name: string;
  readonly id: string;
  readonly level: number;
  readonly line: string;
  readonly weight: number;
}): AffixTierOption {
  return {
    affix_name: input.affix_name,
    id: input.id,
    level: input.level,
    lines: [input.line],
    weight: input.weight,
  };
}

const CLUSTER_CATALOG: ClusterJewelCatalog = {
  jewels: [
    {
      base_name: "Small Cluster Jewel",
      max_nodes: 3,
      max_notables: 1,
      max_sockets: 0,
      min_nodes: 2,
      size: "Small",
      skills: [
        skillDef("affliction_armour", "Armour", ["15% increased Armour"]),
        skillDef("affliction_maximum_life", "Life", ["4% increased maximum Life"]),
      ],
    },
    {
      base_name: "Medium Cluster Jewel",
      max_nodes: 6,
      max_notables: 2,
      max_sockets: 1,
      min_nodes: 4,
      size: "Medium",
      skills: [
        skillDef("affliction_area_damage", "Area Damage", ["10% increased Area Damage"]),
        skillDef("affliction_critical_chance", "Critical Chance", [
          "15% increased Critical Strike Chance",
        ]),
      ],
    },
    {
      base_name: "Large Cluster Jewel",
      max_nodes: 12,
      max_notables: 3,
      max_sockets: 2,
      min_nodes: 8,
      size: "Large",
      skills: [
        skillDef("affliction_bow_damage", "Bow Damage", ["12% increased Damage with Bows"]),
        skillDef("affliction_physical_damage", "Physical Damage", [
          "12% increased Physical Damage",
        ]),
        skillDef("affliction_trap_and_mine_damage", "Trap and Mine Damage", [
          "12% increased Trap Damage",
          "12% increased Mine Damage",
        ]),
      ],
    },
  ],
};

const CLUSTER_PREFIXES: readonly AffixGroupOption[] = [
  {
    affix_type: "prefix",
    display_label: "Added Small Passive Skills have 35% increased effect",
    group: "AfflictionJewelSmallPassivesEffect",
    mod_tags: [],
    source: "cluster_jewel",
    tiers: [
      tierDef({
        affix_name: "Introspective",
        id: "AfflictionJewelSmallPassivesEffect3",
        level: 84,
        line: "Added Small Passive Skills have 35% increased effect",
        weight: 200,
      }),
      tierDef({
        affix_name: "Potent",
        id: "AfflictionJewelSmallPassivesEffect2",
        level: 68,
        line: "Added Small Passive Skills have 25% increased effect",
        weight: 300,
      }),
    ],
  },
  {
    affix_type: "prefix",
    display_label: "Added Small Passive Skills also grant: +(8-10) to Maximum Life",
    group: "AfflictionJewelSmallPassivesLife",
    mod_tags: ["resource", "life"],
    source: "cluster_jewel",
    tiers: [
      tierDef({
        affix_name: "Sanguine",
        id: "AfflictionJewelSmallPassivesLife3",
        level: 84,
        line: "Added Small Passive Skills also grant: +(8-10) to Maximum Life",
        weight: 300,
      }),
      tierDef({
        affix_name: "Hale",
        id: "AfflictionJewelSmallPassivesLife1",
        level: 1,
        line: "Added Small Passive Skills also grant: +(2-4) to Maximum Life",
        weight: 400,
      }),
    ],
  },
];

const CLUSTER_SUFFIXES: readonly AffixGroupOption[] = [
  {
    affix_type: "suffix",
    display_label: "Added Small Passive Skills also grant: +4% to All Elemental Resistances",
    group: "AfflictionJewelSmallPassivesAllRes",
    mod_tags: ["elemental", "resistance"],
    source: "cluster_jewel",
    tiers: [
      tierDef({
        affix_name: "of the Rainbow",
        id: "AfflictionJewelSmallPassivesAllRes3",
        level: 84,
        line: "Added Small Passive Skills also grant: +4% to All Elemental Resistances",
        weight: 250,
      }),
      tierDef({
        affix_name: "of the Prism",
        id: "AfflictionJewelSmallPassivesAllRes1",
        level: 50,
        line: "Added Small Passive Skills also grant: +2% to All Elemental Resistances",
        weight: 400,
      }),
    ],
  },
  {
    affix_type: "suffix",
    display_label: "Added Small Passive Skills also grant: +(6-8) to Strength",
    group: "AfflictionJewelSmallPassivesStrength",
    mod_tags: ["attribute"],
    source: "cluster_jewel",
    tiers: [
      tierDef({
        affix_name: "of the Titan",
        id: "AfflictionJewelSmallPassivesStrength3",
        level: 84,
        line: "Added Small Passive Skills also grant: +(6-8) to Strength",
        weight: 300,
      }),
    ],
  },
];

export { CLUSTER_CATALOG, CLUSTER_PREFIXES, CLUSTER_SUFFIXES };
export { CLUSTER_NOTABLES_BY_SKILL } from "./cluster-notables";
