import { STAT } from "../stats/stat-catalog";
import type { StatRow } from "../stats/stat-row";

interface SidebarSection {
  readonly title: string;
  readonly rows: readonly StatRow[];
}

/** Sidebar sections, in the order of the upstream PoB sidebar. A game hides the rows it lacks. */
const SIDEBAR_SECTIONS: readonly SidebarSection[] = [
  {
    rows: [
      STAT.totalDps,
      STAT.combinedDps,
      STAT.fullDps,
      STAT.averageDamage,
      STAT.speed,
      STAT.hitChance,
      STAT.critChance,
      STAT.critMultiplier,
      STAT.accuracyHitChance,
      STAT.igniteDps,
      STAT.bleedDps,
      STAT.poisonDps,
      STAT.impaleDps,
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
      STAT.armour,
      STAT.physicalDamageReduction,
      STAT.evasion,
      STAT.meleeEvadeChance,
      STAT.blockChance,
      STAT.spellBlockChance,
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
      STAT.maxHit,
      STAT.lifeRegen,
      STAT.manaRegen,
      STAT.energyShieldRegen,
      STAT.energyShieldRecharge,
      STAT.lifeRecharge,
    ],
    title: "Survivability",
  },
];

export { SIDEBAR_SECTIONS };
