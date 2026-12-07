import { STAT } from "../stats/stat-catalog";
import type { StatMap } from "../backend/types";
import type { StatRow } from "../stats/stat-row";

interface SidebarSection {
  readonly title: string;
  readonly rows: readonly StatRow[];
}

const ZERO = 0;

function hasPositive(stats: StatMap, key: string): boolean {
  const value = stats[key];
  return typeof value === "number" && value > ZERO;
}

/** Context-aware speed label matching upstream PoB's trigger, spell, attack, and hit rate rows. */
function skillSpeedLabel(stats: StatMap): string {
  if (hasPositive(stats, "TriggerTime") || hasPositive(stats, "SkillTriggerRate")) {
    return "Trigger Rate";
  }
  if (hasPositive(stats, "CastRate")) {
    return "Cast Rate";
  }
  if (hasPositive(stats, "Accuracy") || hasPositive(stats, "AccuracyHitChance")) {
    return "Attack Rate";
  }
  if (hasPositive(stats, "HitSpeed")) {
    return "Hit Rate";
  }
  return "Speed";
}

const SIDEBAR_SPEED: StatRow = { ...STAT.speed, labelFor: skillSpeedLabel };

/** Sidebar sections, in the order of the upstream PoB sidebar. A game hides the rows it lacks. */
const SIDEBAR_SECTIONS: readonly SidebarSection[] = [
  {
    rows: [
      STAT.totalDps,
      STAT.combinedDps,
      STAT.fullDps,
      STAT.fullDotDps,
      STAT.averageDamage,
      STAT.averageBurstDamage,
      SIDEBAR_SPEED,
      STAT.hitSpeed,
      STAT.hitChance,
      STAT.critChance,
      STAT.critMultiplier,
      STAT.accuracyHitChance,
      STAT.skillDotDps,
      STAT.igniteDps,
      STAT.bleedDps,
      STAT.corruptingBloodDps,
      STAT.poisonDps,
      STAT.totalPoisonDps,
      STAT.totalDot,
      STAT.impaleDps,
      STAT.mirageDps,
      STAT.cullingDps,
      STAT.manaCost,
      STAT.lifeCost,
      STAT.esCost,
      STAT.wardCost,
      STAT.rageCost,
      STAT.soulCost,
    ],
    title: "Offence",
  },
  { rows: [STAT.str, STAT.dex, STAT.int], title: "Attributes" },
  {
    rows: [
      STAT.life,
      STAT.mana,
      STAT.spirit,
      STAT.energyShield,
      STAT.ward,
      STAT.rage,
      STAT.armour,
      STAT.physicalDamageReduction,
      STAT.evasion,
      STAT.meleeEvadeChance,
      STAT.blockChance,
      STAT.spellBlockChance,
      STAT.attackDodgeChance,
      STAT.spellDodgeChance,
      STAT.spellSuppressionChance,
      STAT.deflectChance,
      STAT.movementSpeed,
      STAT.effectiveMovementSpeed,
    ],
    title: "Defence & Pools",
  },
  {
    rows: [STAT.fireResist, STAT.coldResist, STAT.lightningResist, STAT.chaosResist],
    title: "Resistances",
  },
  {
    rows: [
      STAT.totalEhp,
      STAT.physicalMaxHit,
      STAT.fireMaxHit,
      STAT.coldMaxHit,
      STAT.lightningMaxHit,
      STAT.chaosMaxHit,
      STAT.lifeRegen,
      STAT.lifeLeechRate,
      STAT.manaRegen,
      STAT.manaLeechRate,
      STAT.energyShieldRegen,
      STAT.energyShieldLeechRate,
      STAT.energyShieldRecharge,
      STAT.lifeRecharge,
      STAT.totalBuildDegen,
      STAT.netLifeRegen,
      STAT.netManaRegen,
      STAT.netEnergyShieldRegen,
    ],
    title: "Survivability",
  },
];

export { SIDEBAR_SECTIONS, skillSpeedLabel };
