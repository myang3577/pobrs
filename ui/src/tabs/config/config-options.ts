import { BOSS_INPUT, CUSTOM_MODS_INPUT, ENEMY_LEVEL_INPUT } from "./config-controls";
import type { Game } from "../../backend/types";

type ConfigOptionGroup = "Buffs" | "Charges" | "Enemy" | "Misc" | "Player";

interface ConfigOption {
  readonly name: string;
  readonly label: string;
  readonly kind: "bool" | "number";
  readonly games: readonly Game[];
  readonly group: ConfigOptionGroup;
  readonly min?: number;
  readonly integer?: boolean;
}

interface QuestOption {
  readonly name: string;
  readonly label: string;
}

const BOTH_GAMES: readonly Game[] = ["poe1", "poe2"];
const POE1_ONLY: readonly Game[] = ["poe1"];
const POE2_ONLY: readonly Game[] = ["poe2"];
const NON_NEGATIVE = 0;

const OPTION_GROUPS: readonly ConfigOptionGroup[] = ["Charges", "Buffs", "Enemy", "Player", "Misc"];

function boolOpt(
  group: ConfigOptionGroup,
  games: readonly Game[],
  [name, label]: readonly [string, string],
): ConfigOption {
  return { games, group, kind: "bool", label, name };
}

function intOpt(
  group: ConfigOptionGroup,
  games: readonly Game[],
  [name, label]: readonly [string, string],
): ConfigOption {
  return { games, group, integer: true, kind: "number", label, min: NON_NEGATIVE, name };
}

/** Engine-verified combat, charge, buff, enemy, and penalty config options. */
const CONFIG_OPTIONS: readonly ConfigOption[] = [
  // Charges (bool)
  boolOpt("Charges", BOTH_GAMES, ["usePowerCharges", "Use power charges"]),
  boolOpt("Charges", BOTH_GAMES, ["useFrenzyCharges", "Use frenzy charges"]),
  boolOpt("Charges", BOTH_GAMES, ["useEnduranceCharges", "Use endurance charges"]),
  boolOpt("Charges", POE1_ONLY, ["useBrineCharges", "Use brine charges"]),
  boolOpt("Charges", BOTH_GAMES, ["useSiphoningCharges", "Use siphoning charges"]),
  boolOpt("Charges", BOTH_GAMES, ["useChallengerCharges", "Use challenger charges"]),
  boolOpt("Charges", BOTH_GAMES, ["useBlitzCharges", "Use blitz charges"]),
  boolOpt("Charges", BOTH_GAMES, ["useGhostShrouds", "Use ghost shrouds"]),
  // Charges (override counts)
  intOpt("Charges", BOTH_GAMES, ["overridePowerCharges", "Power charges"]),
  intOpt("Charges", BOTH_GAMES, ["overrideFrenzyCharges", "Frenzy charges"]),
  intOpt("Charges", BOTH_GAMES, ["overrideEnduranceCharges", "Endurance charges"]),
  intOpt("Charges", POE1_ONLY, ["overrideBrineCharges", "Brine charges"]),
  intOpt("Charges", BOTH_GAMES, ["overrideSiphoningCharges", "Siphoning charges"]),
  intOpt("Charges", BOTH_GAMES, ["overrideChallengerCharges", "Challenger charges"]),
  intOpt("Charges", BOTH_GAMES, ["overrideBlitzCharges", "Blitz charges"]),
  intOpt("Charges", BOTH_GAMES, ["overrideGhostShrouds", "Ghost shrouds"]),
  intOpt("Charges", BOTH_GAMES, ["overrideInspirationCharges", "Inspiration charges"]),
  intOpt("Charges", BOTH_GAMES, ["overrideBloodCharges", "Blood charges"]),
  intOpt("Charges", BOTH_GAMES, ["overrideSpiritCharges", "Spirit charges"]),
  intOpt("Charges", POE1_ONLY, ["overrideSpiritInfusion", "Spirit infusion"]),
  intOpt("Charges", BOTH_GAMES, ["overrideCrabBarriers", "Crab barriers"]),
  // Buffs (bool)
  boolOpt("Buffs", BOTH_GAMES, ["buffOnslaught", "Onslaught"]),
  boolOpt("Buffs", BOTH_GAMES, ["buffArcaneSurge", "Arcane Surge"]),
  boolOpt("Buffs", POE1_ONLY, ["buffFortification", "Fortification"]),
  boolOpt("Buffs", BOTH_GAMES, ["buffTailwind", "Tailwind"]),
  boolOpt("Buffs", POE1_ONLY, ["buffPhasing", "Phasing"]),
  boolOpt("Buffs", POE1_ONLY, ["buffAdrenaline", "Adrenaline"]),
  boolOpt("Buffs", BOTH_GAMES, ["buffUnholyMight", "Unholy Might"]),
  boolOpt("Buffs", POE1_ONLY, ["buffChaoticMight", "Chaotic Might"]),
  boolOpt("Buffs", POE1_ONLY, ["buffElusive", "Elusive"]),
  boolOpt("Buffs", POE2_ONLY, ["buffLifetap", "Lifetap"]),
  boolOpt("Buffs", POE2_ONLY, ["buffConsecratedGround", "Consecrated Ground"]),
  boolOpt("Buffs", POE2_ONLY, ["useRage", "Use Rage"]),
  // Buff numbers
  intOpt("Buffs", POE1_ONLY, ["overrideFortification", "Fortification stacks"]),
  intOpt("Buffs", POE1_ONLY, ["overrideBuffElusive", "Elusive effect %"]),
  intOpt("Buffs", BOTH_GAMES, ["multiplierRage", "Rage"]),
  intOpt("Buffs", POE2_ONLY, ["multiplierTailwind", "Tailwind stacks"]),
  // Enemy state (bool)
  boolOpt("Enemy", BOTH_GAMES, ["conditionEnemyShocked", "Enemy is Shocked"]),
  boolOpt("Enemy", BOTH_GAMES, ["conditionEnemyChilled", "Enemy is Chilled"]),
  boolOpt("Enemy", POE1_ONLY, ["conditionEnemyScorched", "Enemy is Scorched"]),
  boolOpt("Enemy", POE1_ONLY, ["conditionEnemyBrittle", "Enemy is Brittle"]),
  boolOpt("Enemy", POE1_ONLY, ["conditionEnemySapped", "Enemy is Sapped"]),
  boolOpt("Enemy", BOTH_GAMES, ["conditionEnemyFrozen", "Enemy is Frozen"]),
  boolOpt("Enemy", BOTH_GAMES, ["conditionEnemyIgnited", "Enemy is Ignited"]),
  boolOpt("Enemy", POE1_ONLY, ["conditionEnemyBleeding", "Enemy is Bleeding"]),
  boolOpt("Enemy", POE2_ONLY, ["conditionEnemyPinned", "Enemy is Pinned"]),
  boolOpt("Enemy", POE2_ONLY, ["conditionEnemyStunned", "Enemy is Stunned"]),
  boolOpt("Enemy", POE2_ONLY, ["conditionEnemyHeavyStunned", "Enemy is Heavy Stunned"]),
  boolOpt("Enemy", POE2_ONLY, ["conditionEnemyArmourBroken", "Enemy Armour is Broken"]),
  boolOpt("Enemy", POE2_ONLY, ["conditionEnemyCriticalWeakness", "Enemy has Critical Weakness"]),
  boolOpt("Enemy", POE2_ONLY, ["conditionEnemyFireExposure", "Enemy has Fire Exposure"]),
  boolOpt("Enemy", POE2_ONLY, ["conditionEnemyColdExposure", "Enemy has Cold Exposure"]),
  boolOpt("Enemy", POE2_ONLY, ["conditionEnemyLightningExposure", "Enemy has Lightning Exposure"]),
  boolOpt("Enemy", BOTH_GAMES, ["conditionEnemyMoving", "Enemy is moving"]),
  // Enemy numbers
  intOpt("Enemy", BOTH_GAMES, ["conditionShockEffect", "Shock effect %"]),
  intOpt("Enemy", POE1_ONLY, ["conditionEnemyChilledEffect", "Chill effect %"]),
  intOpt("Enemy", POE1_ONLY, ["conditionScorchedEffect", "Scorch effect %"]),
  intOpt("Enemy", POE1_ONLY, ["conditionBrittleEffect", "Brittle effect %"]),
  intOpt("Enemy", POE1_ONLY, ["conditionSapEffect", "Sap effect %"]),
  intOpt("Enemy", POE2_ONLY, ["multiplierArmourBreak", "Armour break amount"]),
  intOpt("Enemy", BOTH_GAMES, ["multiplierWitheredStackCount", "Withered stacks"]),
  intOpt("Enemy", POE2_ONLY, ["enemyCriticalWeaknessStacks", "Critical Weakness stacks"]),
  intOpt("Enemy", POE2_ONLY, ["multiplierBleedsOnEnemy", "Bleed stacks on enemy"]),
  intOpt("Enemy", POE2_ONLY, ["multiplierPoisonOnEnemy", "Poison stacks on enemy"]),
  intOpt("Enemy", POE2_ONLY, ["multiplierIgniteOnEnemy", "Ignite stacks on enemy"]),
  // Player conditions
  boolOpt("Player", BOTH_GAMES, ["conditionLowLife", "You are on Low Life"]),
  boolOpt("Player", BOTH_GAMES, ["conditionFullLife", "You are on Full Life"]),
  boolOpt("Player", BOTH_GAMES, ["conditionUsingFlask", "You are using a Flask"]),
  // Misc (signed integer)
  {
    games: BOTH_GAMES,
    group: "Misc",
    integer: true,
    kind: "number",
    label: "Resistance penalty",
    name: "resistancePenalty",
  },
];

/** Default-on PoE 2 campaign quest rewards (`DEFAULT_QUESTS` in `pob-poe2`). */
const POE2_QUEST_OPTIONS: readonly QuestOption[] = [
  { label: "Act 1 Clearfell — Beira (+10% Cold Resistance)", name: "questAct 1ClearfellBeira" },
  {
    label: "Act 1 Freythorn — King in the Mists (+30 Spirit)",
    name: "questAct 1FreythornKing In The Mists",
  },
  {
    label: "Act 1 Ogham Manor — Candlemass (+20 maximum Life)",
    name: "questAct 1Ogham ManorCandlemass",
  },
  {
    label: "Act 2 Spires of Deshar — Sisters of Garukhan (+10% Lightning Resistance)",
    name: "questAct 2Spires of DesharSisters of Garukhan Shrine",
  },
  { label: "Act 3 Azak Bog — Ignagduk (+30 Spirit)", name: "questAct 3Azak BogIgnagduk" },
  {
    label: "Act 3 Jiquani's Machinarium — Blackjaw (+10% Fire Resistance)",
    name: "questAct 3Jiquani's MachinariumBlackjaw",
  },
  {
    label: "Act 4 Eye of Hinekora — Silent Hall (5% increased Maximum Mana)",
    name: "questAct 4Eye of HinekoraSilent Hall",
  },
  {
    label: "Interlude 2 Khari Crossing — Molten Shrine (5% increased maximum Life)",
    name: "questInterlude 2Khari CrossingMolten Shrine",
  },
  {
    label: "Interlude 3 Kriar Village — Lythara (+40 Spirit)",
    name: "questInterlude 3Kriar VillageLythara",
  },
];

const SHARED_DEDICATED_INPUTS: readonly string[] = [
  BOSS_INPUT,
  ENEMY_LEVEL_INPUT,
  CUSTOM_MODS_INPUT,
];

const POE1_CHARACTER_INPUTS: readonly string[] = ["bandit", "pantheonMajorGod", "pantheonMinorGod"];

function optionsFor(game: Game): readonly ConfigOption[] {
  return CONFIG_OPTIONS.filter((option) => option.games.includes(game));
}

function dedicatedInputsFor(game: Game): ReadonlySet<string> {
  const names = [...SHARED_DEDICATED_INPUTS, ...optionsFor(game).map((option) => option.name)];
  if (game === "poe1") {
    names.push(...POE1_CHARACTER_INPUTS);
  } else {
    names.push(...POE2_QUEST_OPTIONS.map((quest) => quest.name));
  }
  return new Set(names);
}

export { CONFIG_OPTIONS, OPTION_GROUPS, POE2_QUEST_OPTIONS, dedicatedInputsFor, optionsFor };
export { BOSS_INPUT, ENEMY_LEVEL_INPUT } from "./config-controls";
export type { ConfigOption };
