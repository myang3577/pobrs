// Parses raw Path of Building item text into the sections of the item card.

// Indexes, zero, one, and format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The draft is a mutable accumulator that only this file uses.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

type ItemRarity = "MAGIC" | "NORMAL" | "RARE" | "UNIQUE";

type ModKind = "crafted" | "enchant" | "explicit" | "fractured" | "implicit";

interface ItemMod {
  readonly kind: ModKind;
  readonly text: string;
}

interface ItemProperty {
  readonly label: string;
  readonly value: string;
}

/** The sections of an item card, in display order. */
interface ItemDisplay {
  readonly rarity: ItemRarity;
  readonly name: string;
  /** The base type line. Magic and Normal items have one name line only. */
  readonly baseType: string | undefined;
  readonly properties: readonly ItemProperty[];
  readonly requirements: readonly string[];
  readonly enchants: readonly ItemMod[];
  readonly implicits: readonly ItemMod[];
  readonly explicits: readonly ItemMod[];
  readonly flags: readonly string[];
}

interface DraftMod extends ItemMod {
  /** The variants that have the mod. Undefined when the mod has no variant tag. */
  readonly variants: readonly number[] | undefined;
}

interface Draft {
  properties: ItemProperty[];
  requirements: string[];
  mods: DraftMod[];
  flags: string[];
  implicitCount: number;
  variantCount: number;
  selectedVariant: number | undefined;
}

const SEPARATOR = /^-{4,}$/u;
const TAGS = /^(?:\{[^}]*\})+/u;
const MOD_SUFFIX = /\s+\((?<kind>crafted|fractured|enchant|implicit)\)\s*$/iu;
const KEY_VALUE = /^(?<key>[A-Za-z][A-Za-z ]*?):\s*(?<value>.*)$/u;
const VARIANT_TAG = /\{variant:(?<list>[\d,]+)\}/u;
const REQUIRES = /^Requires\s+(?<list>.+)$/u;
// Standalone influence marker lines of PoB item text.
const INFLUENCE_LINE =
  /^(?:Shaper|Elder|Crusader|Redeemer|Hunter|Warlord|Searing Exarch|Eater of Worlds) Item$/u;
const FLAG_LINES = new Set(["Corrupted", "Mirrored", "Split", "Unidentified"]);
const PROPERTY_KEYS = new Set([
  "Armour",
  "Attacks per Second",
  "Block",
  "Chance to Block",
  "Charm Slots",
  "Critical Strike Chance",
  "Energy Shield",
  "Evasion",
  "Evasion Rating",
  "Item Level",
  "Limited to",
  "Physical Damage",
  "Elemental Damage",
  "Chaos Damage",
  "Quality",
  "Radius",
  "Sockets",
  "Spirit",
  "Ward",
  "Weapon Range",
]);
// Lines that PoB keeps in the item text but the game does not show.
const HIDDEN_KEYS = new Set([
  "ArmourBasePercentile",
  "Base Variant",
  "Catalyst",
  "CatalystQuality",
  "Cluster Jewel Node Count",
  "Cluster Jewel Skill",
  "Crafted",
  "EnergyShieldBasePercentile",
  "EvasionBasePercentile",
  "Has Alt Variant",
  "Has Second Alt Variant",
  "Intangibility",
  "Item Class",
  "League",
  "Memory Strands",
  "Prefix",
  "Rune",
  "Selected Alt Variant",
  "Selected Alt Variant Five",
  "Selected Alt Variant Four",
  "Selected Alt Variant Three",
  "Selected Alt Variant Two",
  "Selected Base Variant",
  "Selected Second Alt Variant",
  "Selected Variant Group",
  "Selected Version",
  "Source",
  "Suffix",
  "Talisman Tier",
  "Unique ID",
  "Unreleased",
  "Version",
  "WardBasePercentile",
]);
const KIND_TAGS: readonly ModKind[] = ["crafted", "fractured", "enchant", "implicit"];

function parseRarity(line: string | undefined): ItemRarity | undefined {
  const match = /^Rarity:\s*(?<rarity>\w+)/u.exec(line ?? "");
  switch (match?.groups?.["rarity"]?.toUpperCase()) {
    case "UNIQUE":
    case "RELIC": {
      return "UNIQUE";
    }
    case "RARE": {
      return "RARE";
    }
    case "MAGIC": {
      return "MAGIC";
    }
    case undefined: {
      return undefined;
    }
    default: {
      return "NORMAL";
    }
  }
}

function modKind(line: string, tags: string, implicit: boolean): ModKind {
  const suffix = MOD_SUFFIX.exec(line)?.groups?.["kind"]?.toLowerCase();
  const found = KIND_TAGS.find((kind) => kind === suffix || tags.includes(`{${kind}}`));
  if (found !== undefined) {
    return found;
  }
  if (implicit) {
    return "implicit";
  }
  return "explicit";
}

function addMod(draft: Draft, line: string): void {
  const tags = TAGS.exec(line)?.[0] ?? "";
  const variants = VARIANT_TAG.exec(tags)?.groups?.["list"]?.split(",").map(Number);
  const implicit = draft.implicitCount > 0;
  draft.implicitCount = Math.max(0, draft.implicitCount - 1);
  const text = line.slice(tags.length).replace(MOD_SUFFIX, "").trim();
  if (text !== "") {
    draft.mods.push({ kind: modKind(line, tags, implicit), text, variants });
  }
}

function propertyValue(key: string, value: string): string {
  if (key === "Quality" && /^\d+$/u.test(value)) {
    return `+${value}%`;
  }
  return value;
}

/** Handles a `Key: value` line. Returns false when the line is not an item header line. */
function addKeyValue(draft: Draft, key: string, value: string): boolean {
  if (key === "Implicits") {
    draft.implicitCount = Number(value) || 0;
  } else if (key === "Variant") {
    draft.variantCount += 1;
  } else if (key === "Selected Variant") {
    draft.selectedVariant = Number(value) || undefined;
  } else if (key === "LevelReq") {
    draft.requirements.push(`Level ${value}`);
  } else if (PROPERTY_KEYS.has(key)) {
    draft.properties.push({ label: key, value: propertyValue(key, value) });
  } else if (!HIDDEN_KEYS.has(key)) {
    return false;
  }
  return true;
}

function addLine(draft: Draft, raw: string): void {
  const line = raw.trim();
  const keyValue = KEY_VALUE.exec(line);
  const requires = REQUIRES.exec(line);
  if (line === "" || SEPARATOR.test(line) || INFLUENCE_LINE.test(line)) {
    return;
  }
  if (FLAG_LINES.has(line)) {
    draft.flags.push(line);
  } else if (requires?.groups?.["list"] !== undefined) {
    draft.requirements.push(...requires.groups["list"].split(",").map((part) => part.trim()));
  } else if (
    !addKeyValue(draft, keyValue?.groups?.["key"] ?? "", keyValue?.groups?.["value"] ?? "")
  ) {
    addMod(draft, line);
  }
}

function inSelectedVariant(mod: DraftMod, draft: Draft): boolean {
  if (mod.variants === undefined || draft.variantCount === 0) {
    return true;
  }
  // PoB selects the last variant when the text does not name one.
  return mod.variants.includes(draft.selectedVariant ?? draft.variantCount);
}

interface Header {
  readonly rarity: ItemRarity;
  readonly name: string;
  readonly baseType: string | undefined;
  /** The lines after the name lines. */
  readonly body: readonly string[];
}

/** Splits the rarity line and the name lines from the rest of the text. */
function parseHeader(raw: string): Header {
  const lines = raw.split(/\r?\n/u);
  const rarityIndex = lines.findIndex((line) => parseRarity(line) !== undefined);
  const rarity = parseRarity(lines[rarityIndex]) ?? "NORMAL";
  let nameCount = 2;
  if (rarity === "MAGIC" || rarity === "NORMAL") {
    nameCount = 1;
  }
  // Without a rarity line (index -1) the whole text is the body.
  const afterRarity = lines.slice(rarityIndex + 1);
  const [name = "", baseType = ""] = afterRarity.slice(0, nameCount).map((line) => line.trim());
  return {
    baseType: baseType || undefined,
    body: afterRarity.slice(nameCount),
    name,
    rarity,
  };
}

/**
 * Parses raw item text. Both the PoB item text and the game copy style work: a separator line
 * starts a new block, and a mod can end with a `(crafted)` style marker or start with
 * `{crafted}` style tags.
 */
function parseItemDisplay(raw: string): ItemDisplay {
  const { rarity, name, baseType, body } = parseHeader(raw);
  const draft: Draft = {
    flags: [],
    implicitCount: 0,
    mods: [],
    properties: [],
    requirements: [],
    selectedVariant: undefined,
    variantCount: 0,
  };
  for (const line of body) {
    addLine(draft, line);
  }
  const mods = draft.mods.filter((mod) => inSelectedVariant(mod, draft));
  return {
    baseType,
    enchants: mods.filter((mod) => mod.kind === "enchant"),
    explicits: mods.filter((mod) => mod.kind !== "enchant" && mod.kind !== "implicit"),
    flags: draft.flags,
    implicits: mods.filter((mod) => mod.kind === "implicit"),
    name,
    properties: draft.properties,
    rarity,
    requirements: draft.requirements,
  };
}

/** The rarity of raw item text. Text without a rarity line is Normal. */
function itemRarity(raw: string): ItemRarity {
  return parseHeader(raw).rarity;
}

export { itemRarity, parseItemDisplay };
export type { ItemMod };
