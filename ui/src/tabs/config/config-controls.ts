/** Enemy tiers of PoB. Upstream treats a missing `enemyIsBoss` input as `Pinnacle`. */
const BOSS_TIERS = ["None", "Boss", "Pinnacle", "Uber"] as const;
const DEFAULT_BOSS_TIER = "Pinnacle";

/**
 * Normalizes a saved `enemyIsBoss` value like upstream `ConfigTab.lua`: title case, and the
 * legacy tiers `Uber Atziri`, `Shaper`, and `Sirus` become `Boss` and `Pinnacle`.
 * A missing or blank value is the default tier. Other values stay as they are.
 */
function normalizeBossTier(saved: string | undefined): string {
  if (saved === undefined || saved.trim() === "") {
    return DEFAULT_BOSS_TIER;
  }
  return saved
    .trim()
    .toLowerCase()
    .replaceAll(/[a-z][a-z0-9]*/gu, (word) => word.replace(/^./u, (first) => first.toUpperCase()))
    .replaceAll("Uber Atziri", "Boss")
    .replaceAll("Shaper", "Pinnacle")
    .replaceAll("Sirus", "Pinnacle");
}

/** The tier options of the select. A saved tier that is not a known one gets its own option. */
function bossTierOptions(tier: string): readonly string[] {
  if (BOSS_TIERS.some((known) => known === tier)) {
    return BOSS_TIERS;
  }
  return [...BOSS_TIERS, tier];
}

interface QuestOption {
  readonly name: string;
  readonly label: string;
}

/** A quest with a choice of rewards. Each choice is the exact mod text that the engine parses. */
interface QuestChoiceOption extends QuestOption {
  readonly choices: readonly string[];
}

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

/**
 * PoE 2 quests with a choice of rewards (`QuestRewards.lua` entries with `Options`). The key is
 * `"quest" .. Description .. Area .. Info`, as `QUEST_CHOICE_KEYS` in `pob-poe2`. Upstream
 * separates the lines of one choice with a newline and a tab.
 */
const POE2_QUEST_CHOICES: readonly QuestChoiceOption[] = [
  {
    choices: [
      "30% increased Charm Charges Gained\n\t+1 Charm Slot",
      "30% increased Charm Effect Duration\n\t+1 Charm Slot",
    ],
    label: "Act 2 Valley of the Titans — Medallion",
    name: "questAct 2Valley of the TitansMedallion",
  },
  {
    choices: [
      "25% increased Stun Threshold",
      "30% increased Elemental Ailment Threshold",
      "25% increased Mana Regeneration Rate",
    ],
    label: "Act 3 Venom Crypts — Venom Draught",
    name: "questAct 3Venom CryptsVenom Draught",
  },
  {
    choices: [
      "30% increased Global Armour, Evasion and Energy Shield",
      "+15% of Armour also applies to Elemental Damage\n\tGain Deflection Rating equal to 12% of " +
        "Evasion Rating\n\t12% faster start of Energy Shield Recharge",
    ],
    label: "Act 4 Eye of Hinekora — Tribal Medicine",
    name: "questAct 4Eye of HinekoraTribal Medicine",
  },
  {
    choices: ["+5 to Dexterity", "+5% to Lightning Resistance"],
    label: "Act 4 Halls Of The Dead — Tawhoa's Test",
    name: "questAct 4Halls Of The DeadTawhoa's Test",
  },
  {
    choices: ["+5 to Intelligence", "+5% to Cold Resistance"],
    label: "Act 4 Halls Of The Dead — Tasalio's Test",
    name: "questAct 4Halls Of The DeadTasalio's Test",
  },
  {
    choices: ["+5 to Strength", "+5% to Fire Resistance"],
    label: "Act 4 Halls Of The Dead — Ngamahu's Test",
    name: "questAct 4Halls Of The DeadNgamahu's Test",
  },
  {
    choices: ["30% increased Life Recovery from Flasks", "30% increased Mana Recovery from Flasks"],
    label: "Act 4 Abandoned Prison — Goddess of Justice",
    name: "questAct 4Abandoned PrisonGoddess of Justice",
  },
  {
    choices: [
      "+5% to all Elemental Resistances",
      "3% increased Movement Speed",
      "15% increased Global Armour, Evasion and Energy Shield",
      "20% increased Presence Area Of Effect",
      "12% increased Cooldown Recovery Rate",
      "+5 to all Attributes",
      "5% increased Experience Gain\n\t-5% to all Elemental Resistances\n\t3% reduced Movement " +
        "Speed\n\t15% reduced Global Armour, Evasion and Energy Shield\n\t20% reduced Presence " +
        "Area Of Effect\n\t12% reduced Cooldown Recovery Rate\n\t5% reduced Attributes",
    ],
    label: "Interlude 2 Qimah — Seven Pillars",
    name: "questInterlude 2QimahSeven Pillars",
  },
];

const BOSS_INPUT = "enemyIsBoss";
const ENEMY_LEVEL_INPUT = "enemyLevel";
const CUSTOM_MODS_INPUT = "customMods";

const ENEMY_LEVEL_MIN = 1;
const ENEMY_LEVEL_MAX = 100;

export {
  BOSS_INPUT,
  bossTierOptions,
  CUSTOM_MODS_INPUT,
  ENEMY_LEVEL_INPUT,
  ENEMY_LEVEL_MAX,
  ENEMY_LEVEL_MIN,
  normalizeBossTier,
  POE2_QUEST_CHOICES,
  POE2_QUEST_OPTIONS,
};
export type { QuestChoiceOption, QuestOption };
