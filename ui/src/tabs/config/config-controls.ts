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

const BOSS_INPUT = "enemyIsBoss";
const ENEMY_LEVEL_INPUT = "enemyLevel";
const CUSTOM_MODS_INPUT = "customMods";

const ENEMY_LEVEL_MIN = 1;
const ENEMY_LEVEL_MAX = 100;

interface ToggleGroup {
  readonly title: string;
  readonly toggles: readonly { readonly name: string; readonly label: string }[];
}

/** Boolean inputs that both games share. */
const TOGGLE_GROUPS: readonly ToggleGroup[] = [
  {
    title: "Charges",
    toggles: [
      { label: "Use power charges", name: "usePowerCharges" },
      { label: "Use frenzy charges", name: "useFrenzyCharges" },
      { label: "Use endurance charges", name: "useEnduranceCharges" },
    ],
  },
  {
    title: "Buffs",
    toggles: [
      { label: "Onslaught", name: "buffOnslaught" },
      { label: "Arcane Surge", name: "buffArcaneSurge" },
    ],
  },
  {
    title: "Enemy",
    toggles: [
      { label: "Enemy is Shocked", name: "conditionEnemyShocked" },
      { label: "Enemy is moving", name: "conditionEnemyMoving" },
    ],
  },
  {
    title: "Player",
    toggles: [
      { label: "You are on Low Life", name: "conditionLowLife" },
      { label: "You are on Full Life", name: "conditionFullLife" },
      { label: "You are using a Flask", name: "conditionUsingFlask" },
    ],
  },
];

/** Inputs that a dedicated control edits. The general list leaves them out. */
const DEDICATED_INPUTS: ReadonlySet<string> = new Set([
  BOSS_INPUT,
  ENEMY_LEVEL_INPUT,
  CUSTOM_MODS_INPUT,
  "bandit",
  "pantheonMajorGod",
  "pantheonMinorGod",
  ...TOGGLE_GROUPS.flatMap((group) => group.toggles.map(({ name }) => name)),
]);

export {
  BOSS_INPUT,
  bossTierOptions,
  CUSTOM_MODS_INPUT,
  DEDICATED_INPUTS,
  ENEMY_LEVEL_INPUT,
  ENEMY_LEVEL_MAX,
  ENEMY_LEVEL_MIN,
  normalizeBossTier,
  TOGGLE_GROUPS,
};
