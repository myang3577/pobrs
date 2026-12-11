import { STAT } from "../../../stats/stat-catalog";
import type { StatRow } from "../../../stats/stat-row";
import { row } from "../../../stats/stat-row";

interface CalcSection {
  readonly title: string;
  readonly rows: readonly StatRow[];
}

interface CalcCard {
  readonly title: string;
  readonly sections: readonly CalcSection[];
}

function maxHit(type: string, label: string): StatRow {
  return row(`${type}MaximumHitTaken`, `${label} Max Hit`, "int");
}

/** PoB-style breakdown cards. A section that has no values for the build stays hidden. */
const CALC_CARDS: readonly CalcCard[] = [
  {
    sections: [
      { rows: [STAT.averageHit, STAT.averageDamage, STAT.totalDps], title: "Hit damage" },
      { rows: [STAT.critChance, STAT.critMultiplier], title: "Critical strikes" },
      { rows: [STAT.speed, STAT.hitChance, STAT.accuracyHitChance], title: "Speed and accuracy" },
      {
        rows: [STAT.igniteDps, STAT.bleedDps, STAT.poisonDps, STAT.impaleDps, STAT.totalDot],
        title: "Ailments and damage over time",
      },
      { rows: [STAT.combinedDps, STAT.fullDps], title: "Combined damage" },
      {
        rows: [STAT.triggerRateCap, STAT.effectiveSourceRate, STAT.skillTriggerRate],
        title: "Triggers",
      },
      {
        rows: [
          STAT.warcryEffect,
          STAT.seismicUptime,
          STAT.seismicExerts,
          STAT.intimidatingUptime,
          STAT.intimidatingExerts,
          STAT.rallyingUptime,
          STAT.rallyingExerts,
          STAT.infernalUptime,
          STAT.infernalExerts,
          STAT.battlemageUptime,
          STAT.battlemageExerts,
          STAT.ancestralUptime,
          STAT.ancestralExerts,
          STAT.warcryUptime,
          STAT.exertedUptime,
          STAT.fistOfWarUptime,
        ],
        title: "Warcries",
      },
      {
        rows: [
          STAT.trapCooldown,
          STAT.trapThrowingSpeed,
          STAT.trapThrowingTime,
          STAT.trapThrowCount,
          STAT.trapTriggerRadius,
          STAT.mineLayingSpeed,
          STAT.mineLayingTime,
          STAT.mineThrowCount,
          STAT.mineDetonationRadius,
          STAT.mineAuraRadius,
        ],
        title: "Traps and mines",
      },
      { rows: [STAT.quantityMultiplier, STAT.sealCooldown], title: "Skill details" },
    ],
    title: "Skill Offence",
  },
  {
    sections: [
      { rows: [STAT.life, STAT.mana, STAT.spirit, STAT.energyShield], title: "Pools" },
      {
        rows: [STAT.armour, STAT.physicalDamageReduction, STAT.evasion, STAT.meleeEvadeChance],
        title: "Mitigation",
      },
      {
        rows: [
          STAT.blockChance,
          STAT.spellBlockChance,
          STAT.spellSuppressionChance,
          STAT.deflectChance,
        ],
        title: "Avoidance",
      },
      {
        rows: [STAT.fireResist, STAT.coldResist, STAT.lightningResist, STAT.chaosResist],
        title: "Resistances",
      },
    ],
    title: "Defence and Mitigation",
  },
  {
    sections: [
      { rows: [STAT.totalEhp], title: "Effective hit pool" },
      {
        rows: [
          maxHit("Physical", "Physical"),
          maxHit("Fire", "Fire"),
          maxHit("Cold", "Cold"),
          maxHit("Lightning", "Lightning"),
          maxHit("Chaos", "Chaos"),
        ],
        title: "Max hit taken",
      },
      {
        rows: [
          STAT.lifeRegen,
          STAT.lifeRecharge,
          STAT.manaRegen,
          STAT.energyShieldRegen,
          STAT.energyShieldRecharge,
        ],
        title: "Regeneration and recharge",
      },
    ],
    title: "Survivability and EHP",
  },
];

export { CALC_CARDS };
export type { CalcCard };
