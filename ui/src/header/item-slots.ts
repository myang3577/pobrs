import type { Game } from "../backend/types";
import { slotsForGame } from "./game-metadata";

const ITEM_TYPE_PATTERNS: readonly (readonly [RegExp, string])[] = [
  [/\b(?:belt|sash|vise|obi)\b/iu, "Belt"],
  [/\b(?:ring|hoop)\b/iu, "Ring"],
  [/\bamulet\b/iu, "Amulet"],
  [/\b(?:helmet|circlet|mask|crown|hat|helm|hood|casque|cap)\b/iu, "Helmet"],
  [/\b(?:gloves|gauntlets|mitts|wraps|bracers)\b/iu, "Gloves"],
  [/\b(?:boots|greaves|slippers|shoes|sandals)\b/iu, "Boots"],
  [/\btincture\b/iu, "Tincture"],
  [/\bflask\b/iu, "Flask"],
  [/\bcharm\b/iu, "Charm"],
  [/prospero's coin/iu, "Prospero's Coin"],
  [/\bgraft\b/iu, "Graft"],
  [/\b(?:shield|buckler|targe)\b/iu, "Shield"],
  [/\bquiver\b/iu, "Quiver"],
  [/\bfocus\b/iu, "Focus"],
  [/\bsceptre\b/iu, "Sceptre"],
  [/\bspear\b/iu, "Spear"],
  [/\b(?:quarterstaff|warstaff|staff)\b/iu, "Staff"],
  [/\b(?:crossbow|bow|greatsword|greataxe|maul|two[- ]hand|trap)\b/iu, "Two Hand"],
  [/\b(?:sword|axe|mace|wand|claw|dagger|flail)\b/iu, "One Hand"],
  [
    /\b(?:body armour|plate|regalia|robe|cuirass|jacket|vest|coat|garb|doublet|brigandine|tunic|mail)\b/iu,
    "Body Armour",
  ],
];

const NO_INFLUENCE_TYPES = new Set([
  "Charm",
  "Flask",
  "Graft",
  "Jewel",
  "Prospero's Coin",
  "Tincture",
]);
const ELDRITCH_TYPES = new Set(["Body Armour", "Boots", "Gloves", "Helmet"]);
/** The influences in upstream `itemLib.influenceInfo.all` order. */
const INFLUENCES: readonly string[] = [
  "Shaper",
  "Elder",
  "Warlord",
  "Hunter",
  "Crusader",
  "Redeemer",
  "Searing Exarch",
  "Eater of Worlds",
];
const CONQUEROR_INFLUENCE_COUNT = 6;
const NO_SOCKET_TYPES = new Set([
  "Amulet",
  "Charm",
  "Flask",
  "Graft",
  "Jewel",
  "Prospero's Coin",
  "Quiver",
  "Tincture",
]);
const FIRST_LINE_INDEX = 0;

function inferItemTypeForGame(game: Game, haystack: string, isJewel: boolean): string | undefined {
  if (isJewel) {
    return "Jewel";
  }
  if (/\btalisman\b/iu.test(haystack)) {
    if (game === "poe2") {
      return "Talisman";
    }
    return "Amulet";
  }
  for (const [pattern, itemType] of ITEM_TYPE_PATTERNS) {
    if (pattern.test(haystack)) {
      return itemType;
    }
  }
  return undefined;
}

function acceptsPoe2Flask(slot: string, haystack: string): boolean {
  if (/life/iu.test(haystack)) {
    return slot === "Flask 1";
  }
  if (/mana/iu.test(haystack)) {
    return slot === "Flask 2";
  }
  return true;
}

function acceptsWeaponSlot(game: Game, base: string, itemType: string): boolean {
  if (base === "Weapon 1") {
    return (
      itemType === "One Hand" ||
      itemType === "Two Hand" ||
      itemType === "Staff" ||
      itemType === "Spear" ||
      itemType === "Talisman" ||
      (game === "poe1" && itemType === "Sceptre")
    );
  }
  return (
    itemType === "Shield" ||
    itemType === "Quiver" ||
    itemType === "Focus" ||
    itemType === "One Hand" ||
    itemType === "Sceptre" ||
    (game === "poe1" && itemType === "Spear")
  );
}

function acceptsConsumableSlot(base: string, check: SlotCheck): boolean {
  if (base.startsWith("Charm ")) {
    return check.itemType === "Charm";
  }
  if (check.game === "poe2") {
    return check.itemType === "Flask" && acceptsPoe2Flask(base, check.haystack);
  }
  return check.itemType === "Flask" || check.itemType === "Tincture";
}

interface SlotCheck {
  readonly game: Game;
  readonly haystack: string;
  readonly itemType: string;
}

function slotAcceptsInferredType(slot: string, check: SlotCheck): boolean {
  const base = slot.replace(/(?: Swap| Set 3)$/u, "");
  if (base === "Weapon 1" || base === "Weapon 2") {
    return acceptsWeaponSlot(check.game, base, check.itemType);
  }
  if (
    base.startsWith("Ring ") ||
    base.startsWith("Graft ") ||
    base.startsWith("Prospero's Coin ")
  ) {
    return base.startsWith(`${check.itemType} `);
  }
  if (base.startsWith("Flask ") || base.startsWith("Charm ")) {
    return acceptsConsumableSlot(base, check);
  }
  return check.itemType === base;
}

interface ItemSlotInput {
  readonly baseName: string;
  readonly game: Game;
  readonly isJewel: boolean;
  readonly raw: string;
}

/** Equipment slots that can accept an item in `game` (empty for jewels). */
function compatibleSlotsForItem(input: ItemSlotInput): readonly string[] {
  const { baseName, game, isJewel, raw } = input;
  if (isJewel) {
    return [];
  }
  const slots = slotsForGame(game);
  const firstLine = raw.split("\n")[FIRST_LINE_INDEX] ?? "";
  const haystack = `${baseName} ${firstLine}`;
  const itemType = inferItemTypeForGame(game, haystack, false);
  if (itemType === undefined) {
    return slots;
  }
  return slots.filter((slot) => slotAcceptsInferredType(slot, { game, haystack, itemType }));
}

interface ItemCraftCapabilities {
  readonly anoint_slots: number;
  readonly enchant_slots: number;
  readonly can_corrupt: boolean;
  readonly can_add_implicit: boolean;
  readonly can_catalyst: boolean;
  readonly influence_options: readonly string[];
  readonly can_socket: boolean;
}

interface ItemCapabilitiesInput {
  readonly baseName: string;
  readonly game: Game;
  readonly raw: string;
  readonly sockets: string;
}

function canAnointItem(input: ItemCapabilitiesInput, itemType: string | undefined): boolean {
  const { baseName, game, raw } = input;
  const poe1Talisman =
    game === "poe1" && (/\btalisman\b/iu.test(baseName) || raw.includes("Talisman Tier:"));
  if (poe1Talisman) {
    return false;
  }
  return (
    itemType === "Amulet" ||
    /can be anointed/iu.test(raw) ||
    (game === "poe2" && /^raven-touched$/imu.test(raw))
  );
}

function canSocketItem(input: ItemCapabilitiesInput, itemType: string | undefined): boolean {
  const { baseName, raw, sockets } = input;
  return (
    sockets.trim() !== "" ||
    /abyssal socket|has [12] sockets?|as though it was/iu.test(raw) ||
    (!NO_SOCKET_TYPES.has(itemType ?? "") &&
      !(itemType === "Ring" && !/\bunset\b/iu.test(baseName)) &&
      !(itemType === "Belt" && !/\b(?:stygian|vise)\b/iu.test(baseName)))
  );
}

/** The influences of the item: the eldritch ones only on armour and on Eater of Worlds items. */
function influenceOptions(
  game: Game,
  raw: string,
  itemType: string | undefined,
): readonly string[] {
  if (game !== "poe1" || NO_INFLUENCE_TYPES.has(itemType ?? "")) {
    return [];
  }
  if (ELDRITCH_TYPES.has(itemType ?? "") || /if the eater of worlds is dominant/iu.test(raw)) {
    return INFLUENCES;
  }
  return INFLUENCES.filter((_name, index) => index < CONQUEROR_INFLUENCE_COUNT);
}

const CATALYST_TYPES: Readonly<Record<Game, readonly string[]>> = {
  poe1: ["Ring", "Amulet", "Belt"],
  poe2: ["Ring", "Amulet", "Jewel"],
};

const NO_ANOINTS = 0;
const ONE_ANOINT = 1;
const EXTRA_ENCHANTS = /^can have (?<count>[1-3]) additional enchantment modifiers$/imu;

function anointSlots(input: ItemCapabilitiesInput, itemType: string | undefined): number {
  if (!canAnointItem(input, itemType)) {
    return NO_ANOINTS;
  }
  return ONE_ANOINT + Number(EXTRA_ENCHANTS.exec(input.raw)?.groups?.["count"] ?? NO_ANOINTS);
}

const ENCHANTABLE_POE1_TYPES = new Set(
  "Belt|Body Armour|Boots|Flask|Gloves|Helmet|One Hand|Sceptre|Staff|Two Hand".split("|"),
);
const NON_CORRUPTIBLE_POE1 = new Set(["Flask", "Viscera"]);
const NON_CORRUPTIBLE_POE2 = new Set(["Charm", "Flask", "Transcendent Limb"]);
const NON_IMPLICIT_POE1 = new Set(["Flask", "Graft", "Tincture", "Viscera"]);
const SECOND_ENCHANT_PATTERN =
  /^can have (?:a second enchantment modifier|[1-3] additional enchantment modifiers)$/imu;
const LOCKED_IMPLICITS_PATTERN = /^implicit modifiers cannot be changed$/imu;
const MAX_ENCHANT_SLOTS = 2;

function enchantSlots(game: Game, raw: string, itemType = ""): number {
  if (game !== "poe1" || !ENCHANTABLE_POE1_TYPES.has(itemType)) {
    return NO_ANOINTS;
  }
  if (SECOND_ENCHANT_PATTERN.test(raw)) {
    return MAX_ENCHANT_SLOTS;
  }
  return ONE_ANOINT;
}

function canCorruptItem(game: Game, raw: string, itemType = ""): boolean {
  if (game === "poe1") {
    return !NON_CORRUPTIBLE_POE1.has(itemType);
  }
  return !/^Sanctified$/imu.test(raw) && !NON_CORRUPTIBLE_POE2.has(itemType);
}

/** Mirrors Rust item craft capability flags for mock-mode items. */
function itemCapabilitiesOf(input: ItemCapabilitiesInput): ItemCraftCapabilities {
  const { baseName, game, raw } = input;
  const firstLine = raw.split("\n")[FIRST_LINE_INDEX] ?? "";
  const isJewel = /\bjewel\b/iu.test(baseName) || /^Item Class:.*Jewel/iu.test(firstLine);
  const itemType = inferItemTypeForGame(game, `${baseName} ${firstLine}`, isJewel);
  const canCorrupt = canCorruptItem(game, raw, itemType);
  const canAddImplicit =
    game === "poe1" &&
    !LOCKED_IMPLICITS_PATTERN.test(raw) &&
    !NON_IMPLICIT_POE1.has(itemType ?? "");
  return {
    anoint_slots: anointSlots(input, itemType),
    can_add_implicit: canAddImplicit,
    can_catalyst: itemType !== undefined && CATALYST_TYPES[game].includes(itemType),
    can_corrupt: canCorrupt,
    can_socket: canSocketItem(input, itemType),
    enchant_slots: enchantSlots(game, raw, itemType),
    influence_options: influenceOptions(game, raw, itemType),
  };
}

export { compatibleSlotsForItem, itemCapabilitiesOf };
