import type { Game } from "../backend/types";

interface ClassMetadata {
  readonly name: string;
  readonly ascendancies: readonly string[];
}

const POE1_CLASSES: readonly ClassMetadata[] = [
  { ascendancies: ["Ascendant", "Reliquarian", "Luminary"], name: "Scion" },
  { ascendancies: ["Juggernaut", "Berserker", "Chieftain"], name: "Marauder" },
  { ascendancies: ["Warden", "Deadeye", "Pathfinder"], name: "Ranger" },
  { ascendancies: ["Occultist", "Elementalist", "Necromancer"], name: "Witch" },
  { ascendancies: ["Slayer", "Gladiator", "Champion"], name: "Duelist" },
  { ascendancies: ["Inquisitor", "Hierophant", "Guardian"], name: "Templar" },
  { ascendancies: ["Assassin", "Trickster", "Saboteur"], name: "Shadow" },
];

const POE2_CLASSES: readonly ClassMetadata[] = [
  { ascendancies: ["Deadeye", "Pathfinder"], name: "Ranger" },
  { ascendancies: ["Amazon", "Spirit Walker", "Ritualist"], name: "Huntress" },
  { ascendancies: ["Titan", "Warbringer", "Smith of Kitava"], name: "Warrior" },
  { ascendancies: ["Tactician", "Witchhunter", "Gemling Legionnaire"], name: "Mercenary" },
  { ascendancies: ["Oracle", "Shaman"], name: "Druid" },
  { ascendancies: ["Infernalist", "Blood Mage", "Lich", "Abyssal Lich"], name: "Witch" },
  { ascendancies: ["Stormweaver", "Chronomancer", "Disciple of Varashta"], name: "Sorceress" },
  { ascendancies: ["Martial Artist", "Invoker", "Acolyte of Chayula"], name: "Monk" },
];

interface ChoiceOption {
  readonly value: string;
  readonly label: string;
}

/** Bandit rewards, with the labels of the PoB config tab. */
const POE1_BANDIT_CHOICES: readonly ChoiceOption[] = [
  { label: "Kill all", value: "None" },
  { label: "Help Oak", value: "Oak" },
  { label: "Help Kraityn", value: "Kraityn" },
  { label: "Help Alira", value: "Alira" },
];

/** Major gods, with the IDs and labels of the PoB config tab. */
const POE1_MAJOR_GODS: readonly ChoiceOption[] = [
  { label: "Nothing", value: "None" },
  { label: "Soul of the Brine King", value: "TheBrineKing" },
  { label: "Soul of Lunaris", value: "Lunaris" },
  { label: "Soul of Solaris", value: "Solaris" },
  { label: "Soul of Arakaali", value: "Arakaali" },
];

/** Minor gods, with the IDs and labels of the PoB config tab. */
const POE1_MINOR_GODS: readonly ChoiceOption[] = [
  { label: "Nothing", value: "None" },
  { label: "Soul of Gruthkul", value: "Gruthkul" },
  { label: "Soul of Yugul", value: "Yugul" },
  { label: "Soul of Abberath", value: "Abberath" },
  { label: "Soul of Tukohama", value: "Tukohama" },
  { label: "Soul of Garukhan", value: "Garukhan" },
  { label: "Soul of Ralakesh", value: "Ralakesh" },
  { label: "Soul of Ryslatha", value: "Ryslatha" },
  { label: "Soul of Shakari", value: "Shakari" },
];

const CORE_SLOTS: readonly string[] = [
  "Weapon 1",
  "Weapon 2",
  "Weapon 1 Swap",
  "Weapon 2 Swap",
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Amulet",
  "Ring 1",
  "Ring 2",
  "Ring 3",
];

const POE1_SLOTS: readonly string[] = [
  ...CORE_SLOTS,
  "Belt",
  "Flask 1",
  "Flask 2",
  "Flask 3",
  "Flask 4",
  "Flask 5",
  "Graft 1",
  "Graft 2",
  "Head",
  "Body",
  "Arm",
  "Leg",
];

const POE2_SLOTS: readonly string[] = [
  "Weapon 1",
  "Weapon 2",
  "Weapon 1 Swap",
  "Weapon 2 Swap",
  "Weapon 1 Set 3",
  "Weapon 2 Set 3",
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Amulet",
  "Ring 1",
  "Ring 2",
  "Ring 3",
  "Belt",
  "Charm 1",
  "Charm 2",
  "Charm 3",
  "Flask 1",
  "Flask 2",
  "Arm 1",
  "Arm 2",
  "Leg 1",
  "Leg 2",
  "Prospero's Coin 1",
  "Prospero's Coin 2",
];

const POE1_SOCKETABLE_SLOTS: readonly string[] = [
  "Weapon 1",
  "Weapon 2",
  "Weapon 1 Swap",
  "Weapon 2 Swap",
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Amulet",
  "Ring 1",
  "Ring 2",
  "Ring 3",
  "Belt",
];

const POE2_SOCKETABLE_SLOTS: readonly string[] = [
  "Weapon 1",
  "Weapon 2",
  "Weapon 1 Swap",
  "Weapon 2 Swap",
  "Weapon 1 Set 3",
  "Weapon 2 Set 3",
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Amulet",
  "Ring 1",
  "Ring 2",
  "Ring 3",
  "Belt",
];

function classesForGame(game: Game): readonly ClassMetadata[] {
  if (game === "poe2") {
    return POE2_CLASSES;
  }
  return POE1_CLASSES;
}

function ascendanciesForClass(game: Game, className: string): readonly string[] {
  const entry = classesForGame(game).find((item) => item.name === className);
  return entry?.ascendancies ?? [];
}

/** All equipment slots of `game`, also those that only some builds can use. */
function slotsForGame(game: Game): readonly string[] {
  if (game === "poe2") {
    return POE2_SLOTS;
  }
  return POE1_SLOTS;
}

/** Equipment slots that can hold socketed skill groups in `game`. */
function socketableSlots(game: Game): readonly string[] {
  if (game === "poe2") {
    return POE2_SOCKETABLE_SLOTS;
  }
  return POE1_SOCKETABLE_SLOTS;
}

const POE1_TOGGLEABLE_SLOTS: ReadonlySet<string> = new Set([
  "Flask 1",
  "Flask 2",
  "Flask 3",
  "Flask 4",
  "Flask 5",
]);

const POE2_TOGGLEABLE_SLOTS: ReadonlySet<string> = new Set([
  "Flask 1",
  "Flask 2",
  "Charm 1",
  "Charm 2",
  "Charm 3",
]);

function isToggleableConsumableSlot(game: Game, slot: string): boolean {
  if (game === "poe2") {
    return POE2_TOGGLEABLE_SLOTS.has(slot);
  }
  return POE1_TOGGLEABLE_SLOTS.has(slot);
}

const WEAPON_SET_1 = 1;
const WEAPON_SET_2 = 2;
const WEAPON_SET_3 = 3;

/** Weapon set (`1..=3`) of a weapon slot, or `undefined` for non-weapon slots. */
function weaponSlotSet(slot: string): number | undefined {
  if (slot === "Weapon 1" || slot === "Weapon 2") {
    return WEAPON_SET_1;
  }
  if (slot === "Weapon 1 Swap" || slot === "Weapon 2 Swap") {
    return WEAPON_SET_2;
  }
  if (slot === "Weapon 1 Set 3" || slot === "Weapon 2 Set 3") {
    return WEAPON_SET_3;
  }
  return undefined;
}

export {
  ascendanciesForClass,
  classesForGame,
  isToggleableConsumableSlot,
  POE1_BANDIT_CHOICES,
  POE1_MAJOR_GODS,
  POE1_MINOR_GODS,
  slotsForGame,
  socketableSlots,
  weaponSlotSet,
};
export type { ChoiceOption };
