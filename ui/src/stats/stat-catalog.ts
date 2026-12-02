import { resist, row } from "./stat-row";
import type { StatRow } from "./stat-row";

function ailment(key: string, label: string): StatRow {
  return { ...row(key, label, "dec1"), positiveOnly: true };
}

/** Every row that the sidebar and the calcs cards show, by name. */
const STAT = {
  accuracyHitChance: row("AccuracyHitChance", "Accuracy Hit Chance", "percent"),
  armour: row("Armour", "Armour", "int"),
  averageDamage: row("AverageDamage", "Average Damage", "dec1"),
  averageHit: row("AverageHit", "Average Hit", "dec1"),
  bleedDps: ailment("BleedDPS", "Bleed DPS"),
  blockChance: row("BlockChance", "Block Chance", "percent"),
  chaosResist: resist("Chaos"),
  coldResist: resist("Cold"),
  combinedDps: row("CombinedDPS", "Combined DPS", "dec1"),
  critChance: row("CritChance", "Crit Chance", "percent"),
  critMultiplier: row("CritMultiplier", "Crit Multiplier", "ratio"),
  deflectChance: {
    ...row("DeflectChance", "Deflect Chance", "percent"),
    game: "poe2",
    positiveOnly: true,
  },
  dex: row("Dex", "Dexterity", "int"),
  effectiveMovementSpeed: row("EffectiveMovementSpeedMod", "Effective Movement Speed", "ratio"),
  energyShield: row("EnergyShield", "Energy Shield", "int"),
  energyShieldRecharge: row("EnergyShieldRecharge", "Energy Shield Recharge", "dec1"),
  energyShieldRegen: row("EnergyShieldRegen", "Energy Shield Regeneration", "dec1"),
  evasion: row("Evasion", "Evasion", "int"),
  fireResist: resist("Fire"),
  fullDps: row("FullDPS", "Full DPS", "dec1"),
  hitChance: row("HitChance", "Hit Chance", "percent"),
  igniteDps: ailment("IgniteDPS", "Ignite DPS"),
  impaleDps: ailment("ImpaleDPS", "Impale DPS"),
  int: row("Int", "Intelligence", "int"),
  life: { ...row("Life", "Life", "int"), unreservedKey: "LifeUnreserved" },
  lifeRecharge: row("LifeRecharge", "Life Recharge", "dec1"),
  lifeRegen: row("LifeRegen", "Life Regeneration", "dec1"),
  lightningResist: resist("Lightning"),
  mana: { ...row("Mana", "Mana", "int"), unreservedKey: "ManaUnreserved" },
  manaRegen: row("ManaRegen", "Mana Regeneration", "dec1"),
  maxHit: {
    ...row("PhysicalMaximumHitTaken", "Max Hit", "int"),
    joinKeys: [
      "FireMaximumHitTaken",
      "ColdMaximumHitTaken",
      "LightningMaximumHitTaken",
      "ChaosMaximumHitTaken",
    ],
    joinLegend: "Phys / Fire / Cold / Light / Chaos",
  },
  meleeEvadeChance: row("MeleeEvadeChance", "Melee Evade Chance", "percent"),
  movementSpeed: row("MovementSpeedMod", "Movement Speed", "ratio"),
  physicalDamageReduction: row("PhysicalDamageReduction", "Physical Damage Reduction", "percent"),
  poisonDps: ailment("PoisonDPS", "Poison DPS"),
  speed: row("Speed", "Speed", "dec2"),
  spellBlockChance: row("SpellBlockChance", "Spell Block Chance", "percent"),
  spellSuppressionChance: row("SpellSuppressionChance", "Spell Suppression Chance", "percent"),
  spirit: { ...row("Spirit", "Spirit", "int"), game: "poe2", unreservedKey: "SpiritUnreserved" },
  str: row("Str", "Strength", "int"),
  totalDot: ailment("TotalDotDPS", "Total DoT DPS"),
  totalDps: row("TotalDPS", "Total DPS", "dec1"),
  totalEhp: row("TotalEHP", "Total EHP", "int"),
} as const satisfies Readonly<Record<string, StatRow>>;

export { STAT };
