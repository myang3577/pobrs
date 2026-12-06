// Jewel type ids, seeds, and stat rolls mirror the fixture data.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

// The fixture helpers keep the item and passive definitions together.
/* oxlint-disable eslint/max-params, eslint/no-ternary */

import type { TimelessJewelTypeOption, TimelessModOption } from "../../types";

interface MockTimelessJewel extends TimelessJewelTypeOption {
  readonly base: string;
  readonly faction: string;
  readonly seed_text: readonly [string, string];
  readonly mods: readonly TimelessModOption[];
}

type Conqueror = readonly [name: string, keystone: string | null];

function mod(id: string, name: string, stat: string, isReplacement = false): TimelessModOption {
  return { id, is_replacement: isReplacement, name, stat_lines: [stat] };
}

function legion(
  info: Pick<MockTimelessJewel, "id" | "name" | "faction" | "seed_text" | "mods">,
  seeds: readonly [min: number, max: number, step: number],
  conquerors: readonly Conqueror[],
  available = true,
): MockTimelessJewel {
  const [seed_min, seed_max, seed_step] = seeds;
  return {
    ...info,
    base: "Timeless Jewel",
    conquerors: conquerors.map(([name, keystone]) => ({
      keystone,
      lut_available: available,
      name,
      variant_text: keystone === null ? name : `${name} (${keystone})`,
    })),
    item_name: info.name,
    seed_max,
    seed_min,
    seed_step,
  };
}

function abyss(
  info: { readonly id: number; readonly base: string; readonly item_name: string },
  conqueror: string,
): MockTimelessJewel {
  const seed_text: MockTimelessJewel["seed_text"] =
    conqueror === "Zorath"
      ? ["Binding ", " souls to phylacteries to sustain "]
      : ["Subjugating ", " souls in the thrall of "];
  return {
    ...info,
    conquerors: [
      { keystone: null, lut_available: false, name: conqueror, variant_text: conqueror },
    ],
    faction: "Abyssal",
    mods: [],
    name: `Abyss ${conqueror}`,
    seed_max: 8000,
    seed_min: 100,
    seed_step: 1,
    seed_text,
  };
}

const TIMELESS_JEWELS: readonly MockTimelessJewel[] = [
  legion(
    {
      faction: "Vaal",
      id: 1,
      mods: [
        mod("vaal_notable_life", "Cult of Blood", "8% increased maximum Life", true),
        mod("vaal_small_fire", "Vaal Fire Damage", "10% increased Fire Damage", true),
      ],
      name: "Glorious Vanity",
      seed_text: ["Bathed in the blood of ", " sacrificed in the name of "],
    },
    [100, 8000, 1],
    [
      ["Xibaqua", "Divine Flesh"],
      ["Zerphi", "Eternal Youth"],
      ["Doryani", "Corrupted Soul"],
      ["Ahuana", "Immortal Ambition"],
      ["Mazcotl", "Immortal Ambition"],
    ],
  ),
  legion(
    {
      faction: "Karui",
      id: 2,
      mods: [
        mod("karui_notable_double_damage", "Double Damage", "5% chance to deal Double Damage"),
        mod("karui_notable_strength", "Strength", "+20 to Strength"),
        mod("karui_notable_attack_speed", "Attack Speed", "10% increased Attack Speed"),
      ],
      name: "Lethal Pride",
      seed_text: ["Commanded leadership over ", " warriors under "],
    },
    [10_000, 18_000, 1],
    [
      ["Kaom", "Strength of Blood"],
      ["Rakiata", "Tempered by War"],
      ["Kiloava", "Glancing Blows"],
      ["Akoya", "Chainbreaker"],
    ],
  ),
  legion(
    {
      faction: "Maraketh",
      id: 3,
      mods: [mod("maraketh_notable_dexterity", "Dexterity", "+20 to Dexterity")],
      name: "Brutal Restraint",
      seed_text: ["Denoted service of ", " dekhara in the akhara of "],
    },
    [500, 8000, 1],
    [
      ["Deshret", "Wind Dancer"],
      ["Asenath", "Dance with Death"],
      ["Nasima", "Second Sight"],
      ["Balbala", "The Traitor"],
    ],
  ),
  legion(
    {
      faction: "Templars",
      id: 4,
      mods: [mod("templar_notable_devotion", "Devotion", "+5 to Devotion")],
      name: "Militant Faith",
      seed_text: ["Carved to glorify ", " new faithful converted by High Templar "],
    },
    [2000, 10_000, 1],
    [
      ["Venarius", "The Agnostic"],
      ["Dominus", "Inner Conviction"],
      ["Avarius", "Power of Purpose"],
      ["Maxarius", "Transcendence"],
    ],
  ),
  legion(
    {
      faction: "Eternal Empire",
      id: 5,
      mods: [
        mod("eternal_notable_minion_damage", "Slum Lord", "80% increased Minion Damage", true),
      ],
      name: "Elegant Hubris",
      seed_text: ["Commissioned ", " coins to commemorate "],
    },
    [2000, 160_000, 20],
    [
      ["Cadiro", "Supreme Decadence"],
      ["Victario", "Supreme Grandstanding"],
      ["Chitus", "Supreme Ego"],
      ["Caspiro", "Supreme Ostentation"],
    ],
  ),
  legion(
    {
      faction: "Kalguur",
      id: 6,
      mods: [
        mod("kalguur_notable_1", "Warding Flasks", "10% increased Flask Effect Duration", true),
      ],
      name: "Heroic Tragedy",
      seed_text: ["Remembrancing ", " songworthy deeds by the line of "],
    },
    [100, 8000, 1],
    [
      ["Vorana", "Black Scythe Training"],
      ["Uhtred", "Celestial Mathematics"],
      ["Medved", "The Unbreaking Circle"],
    ],
    false,
  ),
  abyss({ base: "Murderous Eye Jewel", id: 7, item_name: "Festering Vengeance" }, "Tecrod"),
  abyss({ base: "Searching Eye Jewel", id: 8, item_name: "Extinguishing Grasp" }, "Ulaman"),
  abyss({ base: "Hypnotic Eye Jewel", id: 9, item_name: "Baleful Dominion" }, "Kurgal"),
  abyss({ base: "Ghastly Eye Jewel", id: 10, item_name: "Destructive Aspiration" }, "Amanamu"),
  abyss({ base: "Assembled Eye Jewel", id: 11, item_name: "Reclaimed Malevolence" }, "Zorath"),
];

const FIXTURE_ROLLS: ReadonlyMap<number, number> = new Map([
  [0, 1],
  [500, 0],
  [2000, 0],
  [3000, 2],
]);

function itemText(jewel: MockTimelessJewel, seed: number, conqueror: string): string {
  const [prefix, suffix] = jewel.seed_text;
  const hasRadius = jewel.base === "Timeless Jewel";
  return [
    "Rarity: UNIQUE",
    jewel.item_name,
    jewel.base,
    "Limited to: 1 Historic",
    ...(hasRadius ? ["Radius: Large"] : []),
    "Implicits: 0",
    `${prefix}${seed}${suffix}${conqueror}`,
    `Passives ${hasRadius ? "in radius" : "affected"} are Conquered by the ${jewel.faction}`,
    "Historic",
  ].join("\n");
}

function seedMod(
  jewel: MockTimelessJewel,
  seed: number,
  index: number,
): TimelessModOption | undefined {
  const offset = (seed - jewel.seed_min) / jewel.seed_step;
  const roll = FIXTURE_ROLLS.get(offset) ?? offset;
  return jewel.mods[(roll + index) % jewel.mods.length];
}

function requireConqueror(jewel: MockTimelessJewel, name: string): string {
  const conqueror = jewel.conquerors.find(
    (entry) => entry.name.toLowerCase() === name.trim().toLowerCase(),
  );
  if (conqueror === undefined) {
    throw new Error(`${name} is not a conqueror of ${jewel.name}`);
  }
  return conqueror.name;
}

function validateSeed(jewel: MockTimelessJewel, seed: number): void {
  const { seed_min, seed_max, seed_step } = jewel;
  if (
    !Number.isInteger(seed) ||
    seed < seed_min ||
    seed > seed_max ||
    (seed - seed_min) % seed_step !== 0
  ) {
    throw new Error(`${jewel.name} seeds are ${seed_min} to ${seed_max} in steps of ${seed_step}`);
  }
}

export { FIXTURE_ROLLS, TIMELESS_JEWELS, itemText, requireConqueror, seedMod, validateSeed };
export type { MockTimelessJewel };
