import type { BuildView, Game, StatMap } from "../backend/types";
import { GAME_LABELS } from "../shared/game-labels";
import { STAT } from "../stats/stat-catalog";
import type { StatRow } from "../stats/stat-row";

interface SidebarSection {
  readonly title: string;
  readonly rows: readonly StatRow[];
}

const ZERO = 0;
const SINGLE_HIT = 1;
/** Upstream `data.misc.DotDpsCap` (in-game DoT DPS limit). */
const DEFAULT_DOT_DPS_CAP = 35_791_394;

const SINGLE_DOT_KEYS: readonly string[] = [
  "TotalDot",
  "TotalPoisonDPS",
  "PoisonDPS",
  "TotalIgniteDPS",
  "IgniteDPS",
  "BleedDPS",
  "CorruptingBloodDPS",
  "CausticGroundDPS",
  "BurningGroundDPS",
  "MirageCausticGroundDPS",
  "MirageBurningGroundDPS",
];

function hasPositive(stats: StatMap, key: string): boolean {
  const value = stats[key];
  return typeof value === "number" && value > ZERO;
}

function numberOrZero(stats: StatMap, key: string): number {
  const value = stats[key];
  if (typeof value === "number") {
    return value;
  }
  return ZERO;
}

/**
 * Context-aware speed label matching upstream PoB's trigger, spell, and attack rate rows.
 *
 * Both PoE 1 and PoE 2 emit `CastRate` if and only if the skill is not an attack, so checking
 * key presence avoids mislabeling zero-speed spells that still emit `Accuracy`.
 */
function skillSpeedLabel(stats: StatMap): string {
  if (hasPositive(stats, "TriggerTime") || hasPositive(stats, "SkillTriggerRate")) {
    return "Trigger Rate";
  }
  if (typeof stats["CastRate"] === "number") {
    return "Cast Rate";
  }
  if (hasPositive(stats, "Speed")) {
    return "Attack Rate";
  }
  return "Speed";
}

function showAverageBurst(stats: StatMap): boolean {
  return numberOrZero(stats, "AverageBurstHits") > SINGLE_HIT;
}

function showTotalDotDps(stats: StatMap): boolean {
  const total = stats["TotalDotDPS"];
  if (typeof total !== "number" || total <= ZERO) {
    return false;
  }
  return !SINGLE_DOT_KEYS.some((key) => stats[key] === total);
}

function showFullDotDps(stats: StatMap): boolean {
  const full = stats["FullDotDPS"];
  return typeof full === "number" && full > ZERO && full >= DEFAULT_DOT_DPS_CAP;
}

function showTotalPoisonDps(stats: StatMap): boolean {
  const total = stats["TotalPoisonDPS"];
  return typeof total === "number" && total > ZERO && total !== stats["PoisonDPS"];
}

function withValueKey(base: StatRow, valueKey: string): StatRow {
  return { ...base, valueKey };
}

const SIDEBAR_SPEED: StatRow = {
  ...STAT.speed,
  labelFor: skillSpeedLabel,
  positiveOnly: true,
};

const SIDEBAR_HIT_SPEED: StatRow = {
  ...STAT.hitSpeed,
  showWhen: (stats) => !hasPositive(stats, "TriggerTime"),
};

const SIDEBAR_AVERAGE_BURST: StatRow = {
  ...STAT.averageBurstDamage,
  showWhen: showAverageBurst,
};

const SIDEBAR_FULL_DOT_DPS: StatRow = {
  ...STAT.fullDotDps,
  showWhen: showFullDotDps,
};

const SIDEBAR_TOTAL_POISON_DPS: StatRow = {
  ...STAT.totalPoisonDps,
  showWhen: showTotalPoisonDps,
};

const SIDEBAR_TOTAL_DOT: StatRow = {
  ...STAT.totalDot,
  showWhen: showTotalDotDps,
};

const SIDEBAR_BLOCK_CHANCE = withValueKey(STAT.blockChance, "EffectiveBlockChance");
const SIDEBAR_SPELL_BLOCK_CHANCE = withValueKey(STAT.spellBlockChance, "EffectiveSpellBlockChance");
const SIDEBAR_SPELL_SUPPRESSION_CHANCE = withValueKey(
  STAT.spellSuppressionChance,
  "EffectiveSpellSuppressionChance",
);
const SIDEBAR_LIFE_REGEN = withValueKey(STAT.lifeRegen, "LifeRegenRecovery");
const SIDEBAR_MANA_REGEN = withValueKey(STAT.manaRegen, "ManaRegenRecovery");
const SIDEBAR_ES_REGEN = withValueKey(STAT.energyShieldRegen, "EnergyShieldRegenRecovery");

/** Sidebar sections, in the order of the upstream PoB sidebar. A game hides the rows it lacks. */
const SIDEBAR_SECTIONS: readonly SidebarSection[] = [
  {
    rows: [
      STAT.totalDps,
      STAT.combinedDps,
      STAT.fullDps,
      SIDEBAR_FULL_DOT_DPS,
      STAT.averageDamage,
      SIDEBAR_AVERAGE_BURST,
      SIDEBAR_SPEED,
      STAT.warcryCastTime,
      SIDEBAR_HIT_SPEED,
      STAT.channelTimeToTrigger,
      STAT.trapThrowingTime,
      STAT.trapCooldown,
      STAT.mineLayingTime,
      STAT.trapThrowCount,
      STAT.mineThrowCount,
      STAT.hitChance,
      STAT.critChance,
      STAT.critMultiplier,
      STAT.accuracyHitChance,
      STAT.skillDotDps,
      STAT.igniteDps,
      STAT.bleedDps,
      STAT.corruptingBloodDps,
      STAT.poisonDps,
      SIDEBAR_TOTAL_POISON_DPS,
      SIDEBAR_TOTAL_DOT,
      STAT.impaleDps,
      STAT.mirageDps,
      STAT.cullingDps,
      STAT.sealCooldown,
      STAT.timeMaxSeals,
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
      SIDEBAR_BLOCK_CHANCE,
      SIDEBAR_SPELL_BLOCK_CHANCE,
      STAT.attackDodgeChance,
      STAT.spellDodgeChance,
      SIDEBAR_SPELL_SUPPRESSION_CHANCE,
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
      SIDEBAR_LIFE_REGEN,
      STAT.lifeLeechRate,
      SIDEBAR_MANA_REGEN,
      STAT.manaLeechRate,
      SIDEBAR_ES_REGEN,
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

/** Sidebar text when it has no stat to show. */
function emptySidebarMessage(game: Game, build: BuildView | undefined): string {
  if (build === undefined) {
    return `No ${GAME_LABELS[game]} build imported.`;
  }
  return "Load game data for this game to calculate stats.";
}

export { SIDEBAR_SECTIONS, emptySidebarMessage, skillSpeedLabel };
