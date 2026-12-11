// Mock lists mirror the JSON that the Rust commands return, including null.
/* oxlint-disable unicorn/no-null */

import type { ConfigOption, ConfigSection } from "../../types/config";
import {
  POE1_BANDIT_CHOICES,
  POE1_MAJOR_GODS,
  POE1_MINOR_GODS,
} from "../../../header/game-metadata";
import type { ChoiceOption } from "../../../header/game-metadata";
import type { Game } from "../../types";

type OptionBase = Pick<ConfigOption, "kind" | "label" | "name">;

/** An option of the mock list. Its id is its name. */
function mockOption(base: OptionBase, extra: Partial<ConfigOption> = {}): ConfigOption {
  return {
    choices: [],
    default: null,
    heading: null,
    hide_if_invalid: false,
    id: base.name,
    placeholder: null,
    tooltip: null,
    ...base,
    ...extra,
  };
}

function check(name: string, label: string, extra?: Partial<ConfigOption>): ConfigOption {
  return mockOption({ kind: "check", label, name }, extra);
}

function list(
  [name, label]: readonly [string, string],
  choices: readonly ChoiceOption[],
  defaultValue: string | null,
): ConfigOption {
  return mockOption(
    { kind: "list", label, name },
    { choices: choices.map((choice) => ({ ...choice, tooltip: null })), default: defaultValue },
  );
}

const BOSS_TIERS: readonly ChoiceOption[] = [
  { label: "No", value: "None" },
  { label: "Standard Boss", value: "Boss" },
  { label: "Guardian/Pinnacle Boss", value: "Pinnacle" },
  { label: "Uber Pinnacle Boss", value: "Uber" },
];

const CHARM_GAIN = "30% increased Charm Charges Gained\n\t+1 Charm Slot";
const CHARM_DURATION = "30% increased Charm Effect Duration\n\t+1 Charm Slot";

const ENEMY_STATS: ConfigSection = {
  name: "Enemy Stats",
  options: [
    mockOption({ kind: "count", label: "Enemy Level:", name: "enemyLevel" }),
    list(["enemyIsBoss", "Is the enemy a Boss?"], BOSS_TIERS, "Pinnacle"),
    mockOption({
      kind: "countAllowZero",
      label: "Enemy Fire Resistance:",
      name: "enemyFireResist",
    }),
  ],
};

const COMBAT: readonly ConfigOption[] = [
  check("usePowerCharges", "Do you use Power Charges?"),
  check("useFrenzyCharges", "Do you use Frenzy Charges?"),
  check("buffOnslaught", "Do you have Onslaught?", {
    tooltip: "This will enable the Onslaught buff.",
  }),
];

const POE1_SECTIONS: readonly ConfigSection[] = [
  {
    name: "General",
    options: [
      list(["bandit", "Bandit quest:"], POE1_BANDIT_CHOICES, "None"),
      list(["pantheonMajorGod", "Major God:"], POE1_MAJOR_GODS, "None"),
      list(["pantheonMinorGod", "Minor God:"], POE1_MINOR_GODS, "None"),
      mockOption({ kind: "count", label: "Time spent stationary", name: "conditionStationary" }),
    ],
  },
  {
    name: "Skill Options",
    options: [
      check("FlickerStrikeBypassCD", "Bypass CD?", { heading: "Flicker Strike:" }),
      check("SnipeBypassCD", "Bypass CD?", { heading: "Snipe:" }),
      check("flameWallAddedDamage", "Added Damage?"),
      list(
        ["conditionHaveAugyre", "Augyre:"],
        [
          { label: "Elemental Overload", value: "EleOverload" },
          { label: "Resolute Technique", value: "ResTechnique" },
        ],
        null,
      ),
    ],
  },
  {
    name: "When In Combat",
    options: [
      ...COMBAT,
      check("useBrineCharges", "Do you use Brine Charges?"),
      mockOption({ kind: "count", label: "Rage:", name: "multiplierRage" }),
    ],
  },
  ENEMY_STATS,
];

const POE2_SECTIONS: readonly ConfigSection[] = [
  { name: "When In Combat", options: COMBAT },
  {
    name: "For Effective DPS",
    options: [
      check("conditionEnemyArmourBroken", "Is enemy Armour Broken?"),
      mockOption(
        { kind: "count", label: "Distance to enemy:", name: "enemyDistance" },
        { placeholder: 20 },
      ),
    ],
  },
  ENEMY_STATS,
  {
    name: "Quest Rewards",
    options: [
      check("questAct 1ClearfellBeira", "Act 1: Clearfell", { default: true }),
      list(
        ["questAct 2Valley of the TitansMedallion", "Act 2: Valley of the Titans"],
        [
          { label: "Nothing", value: "None" },
          { label: CHARM_GAIN, value: CHARM_GAIN },
          { label: CHARM_DURATION, value: CHARM_DURATION },
        ],
        "None",
      ),
    ],
  },
];

const SECTIONS: Readonly<Record<Game, readonly ConfigSection[]>> = {
  poe1: POE1_SECTIONS,
  poe2: POE2_SECTIONS,
};

/** Options of the mock lists that the demo builds do not use. */
const UNUSED: ReadonlySet<string> = new Set(["useBrineCharges"]);

/** The config options of the mock game data. */
function mockConfigOptions(game: Game): readonly ConfigSection[] {
  return SECTIONS[game];
}

/** The ids of the options that the demo build of a game uses. */
function mockVisibleOptions(game: Game): readonly string[] {
  return mockConfigOptions(game)
    .flatMap(({ options }) => options.map(({ id }) => id))
    .filter((id) => !UNUSED.has(id));
}

export { mockConfigOptions, mockVisibleOptions };
