/** Enemy tiers of PoB. Upstream treats a missing `enemyIsBoss` input as `Pinnacle`. */
const BOSS_TIERS = ["None", "Boss", "Pinnacle", "Uber"] as const;
const DEFAULT_BOSS_TIER = "Pinnacle";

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
  ...TOGGLE_GROUPS.flatMap((group) => group.toggles.map(({ name }) => name)),
]);

export {
  BOSS_INPUT,
  BOSS_TIERS,
  CUSTOM_MODS_INPUT,
  DEDICATED_INPUTS,
  DEFAULT_BOSS_TIER,
  ENEMY_LEVEL_INPUT,
  ENEMY_LEVEL_MAX,
  ENEMY_LEVEL_MIN,
  TOGGLE_GROUPS,
};
