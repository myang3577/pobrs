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

const POE1_BANDITS = ["None", "Alira", "Kraityn", "Oak"] as const;

const CORE_SLOTS: readonly string[] = [
  "Weapon 1",
  "Weapon 2",
  "Helmet",
  "Body Armour",
  "Gloves",
  "Boots",
  "Amulet",
  "Ring 1",
  "Ring 2",
];

const POE1_SLOTS: readonly string[] = [
  ...CORE_SLOTS,
  "Belt",
  "Flask 1",
  "Flask 2",
  "Flask 3",
  "Flask 4",
  "Flask 5",
];

const POE2_SLOTS: readonly string[] = [
  ...CORE_SLOTS,
  "Ring 3",
  "Belt",
  "Charm 1",
  "Charm 2",
  "Charm 3",
  "Flask 1",
  "Flask 2",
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

function slotsForGame(game: Game): readonly string[] {
  if (game === "poe2") {
    return POE2_SLOTS;
  }
  return POE1_SLOTS;
}

const FLASK_SLOTS: ReadonlySet<string> = new Set([
  "Flask 1",
  "Flask 2",
  "Flask 3",
  "Flask 4",
  "Flask 5",
  "Tincture 1",
  "Tincture 2",
  "Tincture 3",
  "Tincture 4",
  "Tincture 5",
]);

function isFlaskSlot(slot: string): boolean {
  return FLASK_SLOTS.has(slot);
}

export { ascendanciesForClass, classesForGame, isFlaskSlot, POE1_BANDITS, slotsForGame };
