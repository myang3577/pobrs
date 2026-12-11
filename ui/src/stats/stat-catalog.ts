import type { StatRow, StatTone } from "./stat-row";
import { resist, row } from "./stat-row";

function ailment(key: string, label: string, tone?: StatTone): StatRow {
  const base: StatRow = { ...row(key, label, "dec1"), compact: true, positiveOnly: true };
  if (tone === undefined) {
    return base;
  }
  return { ...base, tone };
}

function compactDps(key: string, label: string): StatRow {
  return { ...row(key, label, "dec1"), compact: true };
}

function cost(key: string, label: string, tone: StatTone): StatRow {
  return { ...row(key, label, "int"), positiveOnly: true, tone };
}

function overcapChance(key: string, label: string): StatRow {
  return {
    ...row(key, label, "percent"),
    overcapKey: `${key}OverCap`,
  };
}

function leech(key: string, label: string, tone: StatTone): StatRow {
  return { ...row(key, label, "dec1"), positiveOnly: true, tone };
}

function maxHit(element: string, label: string, tone: StatTone): StatRow {
  return {
    ...row(`${element}MaximumHitTaken`, `${label} Max Hit`, "int"),
    compact: true,
    positiveOnly: true,
    tone,
  };
}

function netRegen(key: string, label: string, tone: StatTone): StatRow {
  return { ...row(key, label, "signedDec1"), nonZeroOnly: true, tone };
}

function regen(key: string, label: string, tone: StatTone): StatRow {
  return { ...row(key, label, "dec1"), tone };
}

/** A time or a number that only some skills have. */
function skillDetail(key: string, label: string): StatRow {
  return { ...row(key, label, "dec2"), positiveOnly: true };
}

/** A part of the time in percent. */
function uptime(key: string, label: string): StatRow {
  return { ...row(key, label, "percent"), positiveOnly: true };
}

/** A radius in metres that only some skills have. */
function radius(key: string, label: string): StatRow {
  return { ...row(`${key}RadiusMetre`, `${label} Radius (m)`, "dec1"), positiveOnly: true };
}

/** The exert count of a warcry, with the prefix of its stat key. */
function exerts(prefix: string, warcry: string): StatRow {
  return { ...row(`${prefix}ExertsCount`, `${warcry} Exerts`, "int"), positiveOnly: true };
}

/** Every row that the sidebar and the calcs cards show, by name. */
const STAT = {
  accuracyHitChance: row("AccuracyHitChance", "Accuracy Hit Chance", "percent"),
  ancestralExerts: exerts("Ancestral", "Ancestral Cry"),
  ancestralUptime: uptime("AncestralUpTimeRatio", "Ancestral Cry Uptime"),
  armour: row("Armour", "Armour", "int"),
  attackDodgeChance: {
    ...overcapChance("AttackDodgeChance", "Attack Dodge Chance"),
    positiveOnly: true,
  },
  averageBurstDamage: ailment("AverageBurstDamage", "Average Burst Damage"),
  averageDamage: compactDps("AverageDamage", "Average Damage"),
  averageHit: compactDps("AverageHit", "Average Hit"),
  battlemageExerts: exerts("BattleCry", "Battlemage's Cry"),
  battlemageUptime: uptime("BattlemageUpTimeRatio", "Battlemage's Cry Uptime"),
  bleedDps: ailment("BleedDPS", "Bleed DPS", "phys"),
  blockChance: overcapChance("BlockChance", "Block Chance"),
  channelTimeToTrigger: skillDetail("ChannelTimeToTrigger", "Channel Time (s)"),
  chaosMaxHit: maxHit("Chaos", "Chaos", "chaos"),
  chaosResist: resist("Chaos"),
  coldMaxHit: maxHit("Cold", "Cold", "cold"),
  coldResist: resist("Cold"),
  combinedDps: compactDps("CombinedDPS", "Combined DPS"),
  corruptingBloodDps: ailment("CorruptingBloodDPS", "Corrupting Blood DPS", "phys"),
  critChance: row("CritChance", "Crit Chance", "percent"),
  critMultiplier: row("CritMultiplier", "Crit Multiplier", "ratio"),
  cullingDps: ailment("CullingDPS", "Culling DPS"),
  deflectChance: {
    ...row("DeflectChance", "Deflect Chance", "percent"),
    game: "poe2",
    positiveOnly: true,
  },
  dex: row("Dex", "Dexterity", "int"),
  effectiveMovementSpeed: row("EffectiveMovementSpeedMod", "Effective Movement Speed", "ratio"),
  effectiveSourceRate: skillDetail("EffectiveSourceRate", "Source Rate"),
  energyShield: { ...row("EnergyShield", "Energy Shield", "int"), compact: true, tone: "es" },
  energyShieldLeechRate: leech("EnergyShieldLeechGainRate", "ES Leech / On Hit", "es"),
  energyShieldRecharge: {
    ...row("EnergyShieldRecharge", "Energy Shield Recharge", "dec1"),
    tone: "es",
  },
  energyShieldRegen: regen("EnergyShieldRegen", "Energy Shield Regeneration", "es"),
  esCost: cost("ESCost", "ES Cost", "es"),
  evasion: row("Evasion", "Evasion", "int"),
  exertedUptime: uptime("ExertedAttackUptimeRatio", "Exerted Attack Uptime"),
  fireMaxHit: maxHit("Fire", "Fire", "fire"),
  fireResist: resist("Fire"),
  fistOfWarUptime: uptime("FistOfWarUptimeRatio", "Fist of War Uptime"),
  fullDotDps: ailment("FullDotDPS", "Full DoT DPS"),
  fullDps: compactDps("FullDPS", "Full DPS"),
  hitChance: row("HitChance", "Hit Chance", "percent"),
  hitSpeed: { ...row("HitSpeed", "Hit Rate", "dec2"), positiveOnly: true },
  igniteDps: ailment("IgniteDPS", "Ignite DPS", "fire"),
  impaleDps: ailment("ImpaleDPS", "Impale DPS"),
  infernalExerts: exerts("Infernal", "Infernal Cry"),
  infernalUptime: uptime("InfernalUpTimeRatio", "Infernal Cry Uptime"),
  int: row("Int", "Intelligence", "int"),
  intimidatingExerts: exerts("Intimidating", "Intimidating Cry"),
  intimidatingUptime: uptime("IntimidatingUpTimeRatio", "Intimidating Cry Uptime"),
  life: {
    ...row("Life", "Life", "int"),
    compact: true,
    tone: "life",
    unreservedKey: "LifeUnreserved",
  },
  lifeCost: cost("LifeCost", "Life Cost", "life"),
  lifeLeechRate: leech("LifeLeechGainRate", "Life Leech / On Hit", "life"),
  lifeRecharge: { ...row("LifeRecharge", "Life Recharge", "dec1"), tone: "life" },
  lifeRegen: regen("LifeRegen", "Life Regeneration", "life"),
  lightningMaxHit: maxHit("Lightning", "Lightning", "lightning"),
  lightningResist: resist("Lightning"),
  mana: {
    ...row("Mana", "Mana", "int"),
    compact: true,
    tone: "mana",
    unreservedKey: "ManaUnreserved",
  },
  manaCost: cost("ManaCost", "Mana Cost", "mana"),
  manaLeechRate: leech("ManaLeechGainRate", "Mana Leech / On Hit", "mana"),
  manaRegen: regen("ManaRegen", "Mana Regeneration", "mana"),
  meleeEvadeChance: row("MeleeEvadeChance", "Melee Evade Chance", "percent"),
  mineAuraRadius: radius("MineAura", "Mine Aura"),
  mineDetonationRadius: radius("MineDetonation", "Mine Detonation"),
  mineLayingSpeed: skillDetail("MineLayingSpeed", "Mine Throw Rate"),
  mineLayingTime: skillDetail("MineLayingTime", "Mine Throwing Time (s)"),
  mineThrowCount: skillDetail("MineThrowCount", "Avg. Mines per Throw"),
  mirageDps: ailment("MirageDPS", "Mirage DPS"),
  movementSpeed: row("MovementSpeedMod", "Movement Speed", "ratio"),
  netEnergyShieldRegen: netRegen("NetEnergyShieldRegen", "Net ES Recovery", "es"),
  netLifeRegen: netRegen("NetLifeRegen", "Net Life Recovery", "life"),
  netManaRegen: netRegen("NetManaRegen", "Net Mana Recovery", "mana"),
  physicalDamageReduction: row("PhysicalDamageReduction", "Physical Damage Reduction", "percent"),
  physicalMaxHit: maxHit("Physical", "Phys", "phys"),
  poisonDps: ailment("PoisonDPS", "Poison DPS", "chaos"),
  quantityMultiplier: {
    ...row("QuantityMultiplier", "Quantity Multiplier", "int"),
    positiveOnly: true,
  },
  rage: { ...row("Rage", "Rage", "int"), positiveOnly: true, tone: "rage" },
  rageCost: cost("RageCost", "Rage Cost", "rage"),
  rallyingExerts: exerts("Rallying", "Rallying Cry"),
  rallyingUptime: uptime("RallyingUpTimeRatio", "Rallying Cry Uptime"),
  sealCooldown: skillDetail("SealCooldown", "Seal Gain Frequency (s)"),
  seismicExerts: exerts("Seismic", "Seismic Cry"),
  seismicUptime: uptime("SeismicUpTimeRatio", "Seismic Cry Uptime"),
  skillDotDps: ailment("TotalDot", "DoT DPS"),
  skillTriggerRate: skillDetail("SkillTriggerRate", "Skill Trigger Rate"),
  soulCost: cost("SoulCost", "Soul Cost", "rage"),
  speed: row("Speed", "Speed", "dec2"),
  spellBlockChance: overcapChance("SpellBlockChance", "Spell Block Chance"),
  spellDodgeChance: {
    ...overcapChance("SpellDodgeChance", "Spell Dodge Chance"),
    positiveOnly: true,
  },
  spellSuppressionChance: overcapChance("SpellSuppressionChance", "Spell Suppression Chance"),
  spirit: {
    ...row("Spirit", "Spirit", "int"),
    game: "poe2",
    tone: "spirit",
    unreservedKey: "SpiritUnreserved",
  },
  str: row("Str", "Strength", "int"),
  timeMaxSeals: skillDetail("TimeMaxSeals", "Time to Gain Max Seals (s)"),
  totalBuildDegen: { ...row("TotalBuildDegen", "Total Degen", "dec1"), positiveOnly: true },
  totalDot: ailment("TotalDotDPS", "Total DoT DPS"),
  totalDps: compactDps("TotalDPS", "Total DPS"),
  totalEhp: { ...row("TotalEHP", "Total EHP", "int"), compact: true },
  totalPoisonDps: ailment("TotalPoisonDPS", "Total Poison DPS", "chaos"),
  trapCooldown: skillDetail("TrapCooldown", "Trap Cooldown (s)"),
  trapThrowCount: skillDetail("TrapThrowCount", "Avg. Traps per Throw"),
  trapThrowingSpeed: skillDetail("TrapThrowingSpeed", "Trap Throw Rate"),
  trapThrowingTime: skillDetail("TrapThrowingTime", "Trap Throwing Time (s)"),
  trapTriggerRadius: radius("TrapTrigger", "Trap Trigger"),
  triggerRateCap: skillDetail("TriggerRateCap", "Trigger Rate Cap"),
  warcryCastTime: skillDetail("WarcryCastTime", "Warcry Cast Time (s)"),
  warcryEffect: { ...row("WarcryEffectMod", "Warcry Effect", "ratio"), positiveOnly: true },
  warcryUptime: uptime("GlobalWarcryUptimeRatio", "Total Warcry Uptime"),
  ward: { ...row("Ward", "Ward", "int"), compact: true, positiveOnly: true, tone: "ward" },
  wardCost: { ...cost("WardCost", "Ward Cost", "ward"), game: "poe2" },
} as const satisfies Readonly<Record<string, StatRow>>;

export { STAT };
