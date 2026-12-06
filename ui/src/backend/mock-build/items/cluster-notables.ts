// Mock cluster notable table mirrors Rust game data definitions with numeric levels and weights.

import type { ClusterJewelNotableOption } from "../../types";

function notableDef(input: {
  readonly affix_type: "prefix" | "suffix";
  readonly id: string;
  readonly level: number;
  readonly mod_tags: readonly string[];
  readonly name: string;
  readonly weight: number;
}): ClusterJewelNotableOption {
  return input;
}

const CLUSTER_NOTABLES_BY_SKILL: Readonly<Record<string, readonly ClusterJewelNotableOption[]>> = {
  affliction_area_damage: [
    notableDef({
      affix_type: "prefix",
      id: "AfflictionNotableToweringThreat",
      level: 50,
      mod_tags: ["life"],
      name: "Towering Threat",
      weight: 400,
    }),
    notableDef({
      affix_type: "suffix",
      id: "AfflictionNotableVastPower",
      level: 68,
      mod_tags: ["damage"],
      name: "Vast Power",
      weight: 300,
    }),
  ],
  affliction_armour: [
    notableDef({
      affix_type: "prefix",
      id: "AfflictionNotableEnduringComposure",
      level: 1,
      mod_tags: ["defences", "armour"],
      name: "Enduring Composure",
      weight: 450,
    }),
  ],
  affliction_bow_damage: [
    notableDef({
      affix_type: "prefix",
      id: "AfflictionNotableArcingShot",
      level: 50,
      mod_tags: ["attack"],
      name: "Arcing Shot",
      weight: 300,
    }),
    notableDef({
      affix_type: "prefix",
      id: "AfflictionNotableFeedTheFury",
      level: 50,
      mod_tags: ["attack", "speed"],
      name: "Feed the Fury",
      weight: 350,
    }),
    notableDef({
      affix_type: "suffix",
      id: "AfflictionNotableMartialProwess",
      level: 68,
      mod_tags: ["attack", "damage"],
      name: "Martial Prowess",
      weight: 250,
    }),
  ],
  affliction_critical_chance: [
    notableDef({
      affix_type: "prefix",
      id: "AfflictionNotablePressurePoints",
      level: 50,
      mod_tags: ["critical"],
      name: "Pressure Points",
      weight: 350,
    }),
    notableDef({
      affix_type: "suffix",
      id: "AfflictionNotableQuickGetaway",
      level: 68,
      mod_tags: ["critical", "speed"],
      name: "Quick Getaway",
      weight: 300,
    }),
  ],
  affliction_maximum_life: [
    notableDef({
      affix_type: "prefix",
      id: "AfflictionNotableFettle",
      level: 1,
      mod_tags: ["resource", "life"],
      name: "Fettle",
      weight: 500,
    }),
    notableDef({
      affix_type: "prefix",
      id: "AfflictionNotableSurgingVitality",
      level: 50,
      mod_tags: ["resource", "life"],
      name: "Surging Vitality",
      weight: 400,
    }),
  ],
  affliction_physical_damage: [
    notableDef({
      affix_type: "prefix",
      id: "AfflictionNotableForceMultiplier",
      level: 50,
      mod_tags: ["physical"],
      name: "Force Multiplier",
      weight: 300,
    }),
    notableDef({
      affix_type: "prefix",
      id: "AfflictionNotableIronBreaker",
      level: 50,
      mod_tags: ["physical"],
      name: "Iron Breaker",
      weight: 300,
    }),
    notableDef({
      affix_type: "suffix",
      id: "AfflictionNotableFuriousAssault",
      level: 68,
      mod_tags: ["physical", "speed"],
      name: "Furious Assault",
      weight: 250,
    }),
    notableDef({
      affix_type: "suffix",
      id: "AfflictionNotableGrimOath",
      level: 68,
      mod_tags: ["physical", "chaos"],
      name: "Grim Oath",
      weight: 200,
    }),
  ],
  affliction_trap_and_mine_damage: [
    notableDef({
      affix_type: "prefix",
      id: "AfflictionNotableGuerillaTactics",
      level: 50,
      mod_tags: ["damage"],
      name: "Guerilla Tactics",
      weight: 350,
    }),
    notableDef({
      affix_type: "suffix",
      id: "AfflictionNotableSetAndForget",
      level: 68,
      mod_tags: ["damage"],
      name: "Set and Forget",
      weight: 250,
    }),
  ],
};

export { CLUSTER_NOTABLES_BY_SKILL };
