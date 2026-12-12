// Parses raw Path of Building item text into the sections of the item card.

// Indexes, zero, one, and format values read clearer as literals.
/* oxlint-disable eslint/max-lines, eslint/no-magic-numbers */

// The draft is a mutable accumulator that only this file uses.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { VariantSelection, VariantTags } from "./variant-lines";
import { addVariantSpec, newVariantSelection, shownLines, variantTagsOf } from "./variant-lines";
import type { ItemCraftState } from "../../../backend/types";

type ItemRarity = "MAGIC" | "NORMAL" | "RARE" | "UNIQUE";

type ItemArtRarity = "FOIL" | "GEM" | "MAGIC" | "NORMAL" | "RARE" | "UNIQUE";

type ModKind = "crafted" | "enchant" | "explicit" | "fractured" | "implicit" | "rune";

interface ItemMod {
  readonly kind: ModKind;
  readonly text: string;
  /** Whether the calculation reads the whole line. */
  readonly supported: boolean;
  /** Whether the user turned the line off. */
  readonly disabled: boolean;
  /** Text with the rolled values. */
  readonly rolledText: string;
  /** Text with the ranges of the values. */
  readonly rangeText: string;
  /** Index of the line in the item text. `null` when the text does not hold the line. */
  readonly source: number | null;
}

interface ItemProperty {
  readonly label: string;
  readonly value: string;
  /** Whether the modifiers or the quality of the item change the value of its base. */
  readonly modified: boolean;
}

/** A line of what a flask, charm, or tincture does when it is used. */
interface ItemUsage {
  readonly text: string;
  /** Whether the modifiers or the quality of the item change a value of its base. */
  readonly modified: boolean;
}

/** The sections of an item card, in display order. */
interface ItemDisplay {
  readonly rarity: ItemRarity;
  /** Visual header rarity tier (distinguishes Foil/Relic and Gem from Normal/Unique). */
  readonly artRarity: ItemArtRarity;
  /** True when the item base carries PoE 2 `Runeforged`/`Runemastered` naming. */
  readonly isRunic: boolean;
  /** Ordered influence and special badge markers (Shaper, Fractured, Veiled, Desecrated, etc.). */
  readonly badgeMarkers: readonly string[];
  readonly name: string;
  /** The base type line. Magic and Normal items have one name line only. */
  readonly baseType: string | undefined;
  readonly influences: readonly string[];
  readonly catalyst: string | undefined;
  readonly runes: readonly string[];
  readonly properties: readonly ItemProperty[];
  /** What a flask, charm, or tincture does when it is used. Only the backend computes it. */
  readonly usage: readonly ItemUsage[];
  readonly requirements: readonly string[];
  readonly enchants: readonly ItemMod[];
  readonly implicits: readonly ItemMod[];
  readonly explicits: readonly ItemMod[];
  readonly flags: readonly string[];
}

interface DraftMod extends ItemMod {
  readonly tags: VariantTags;
}

interface Draft {
  influences: string[];
  specialBadges: string[];
  isFoil: boolean;
  catalystName: string | undefined;
  catalystQuality: string | undefined;
  runes: string[];
  properties: ItemProperty[];
  requirements: string[];
  mods: DraftMod[];
  flags: string[];
  implicitCount: number;
  readonly selection: VariantSelection;
}

const SEPARATOR = /^-{4,}$/u;
const TAGS = /^(?:\{[^}]*\})+/u;
const MOD_SUFFIX = /\s+\((?<kind>crafted|fractured|enchant|implicit)\)\s*$/iu;
const KEY_VALUE = /^(?<key>[A-Za-z][A-Za-z ]*?):\s*(?<value>.*)$/u;
const REQUIRES = /^Requires\s+(?<list>.+)$/u;
const CATALYST_QUALITY_LINE = /^Quality\s+\((?<kind>[^)]+?)\s+Modifiers\):\s*(?<value>.+)$/u;
const CATALYST_BY_DESCRIPTOR: Readonly<Record<string, string>> = {
  attack: "Abrasive",
  attribute: "Intrinsic",
  caster: "Imbued",
  critical: "Unstable",
  defence: "Tempering",
  elemental: "Turbulent",
  "life and mana": "Fertile",
  "physical and chaos": "Noxious",
  prefix: "Sinistral",
  resistance: "Prismatic",
  speed: "Accelerating",
  suffix: "Dextral",
};
// Standalone influence and marker lines of upstream PoB item text.
const INFLUENCE_LINE =
  /^(?<name>Shaper|Elder|Crusader|Redeemer|Hunter|Warlord|Searing Exarch|Eater of Worlds|Synthesised) Item$/u;
const FRACTURED_LINE = /^Fractured Item$/iu;
const VEILED_AFFIX_LINE = /^Veiled (?:Prefix|Suffix)$/iu;
const DESECRATED_AFFIX_LINE = /^Desecrated (?:Prefix|Suffix)$/iu;
const FOIL_LINE = /^Foil Unique(?: \(.+\))?$/iu;
const RUNIC_BASE_NAME = /\b(?:Runeforged|Runemastered)\b/u;
const FOULBORN_TITLE = /^Foulborn /iu;
const VESTIGIAL_PREFIX = /^Vestigial /iu;
const MOD_BADGE_TAGS: readonly (readonly [string, string])[] = [
  ["{desecrated}", "Desecrated"],
  ["{mutated}", "Mutated"],
  ["{veiled}", "Veiled"],
  ["{vestigial}", "Vestigial"],
];
const FLAG_LINES = new Set(["Corrupted", "Mirrored", "Split", "Twice Corrupted", "Unidentified"]);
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
  "Base Type Id",
  "Base Variant",
  "Cluster Jewel Node Count",
  "Cluster Jewel Skill",
  "Crafted",
  "EnergyShieldBasePercentile",
  "EvasionBasePercentile",
  "Has Second Alt Variant",
  "Intangibility",
  "Item Class",
  "League",
  "Memory Strands",
  "Prefix",
  "Selected Base Variant",
  "Selected Second Alt Variant",
  "Source",
  "Suffix",
  "Talisman Tier",
  "Unique ID",
  "Unreleased",
  "WardBasePercentile",
]);
const KIND_TAGS: readonly ModKind[] = ["crafted", "fractured", "enchant", "implicit"];

function parseArtRarity(line: string | undefined): ItemArtRarity | undefined {
  const match = /^Rarity:\s*(?<rarity>\w+)/u.exec(line ?? "");
  switch (match?.groups?.["rarity"]?.toUpperCase()) {
    case "RELIC":
    case "FOIL": {
      return "FOIL";
    }
    case "GEM": {
      return "GEM";
    }
    case "UNIQUE": {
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

function toItemRarity(artRarity: ItemArtRarity): ItemRarity {
  if (artRarity === "FOIL") {
    return "UNIQUE";
  }
  if (artRarity === "GEM") {
    return "NORMAL";
  }
  return artRarity;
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

function addSpecialBadge(draft: Draft, badge: string): void {
  if (!draft.specialBadges.includes(badge)) {
    draft.specialBadges.push(badge);
  }
}

function recordModBadges(draft: Draft, line: string, tags: string): void {
  const lowerTags = tags.toLowerCase();
  for (const [tag, badge] of MOD_BADGE_TAGS) {
    if (lowerTags.includes(tag)) {
      addSpecialBadge(draft, badge);
    }
  }
  if (/\(veiled\)\s*$/iu.test(line)) {
    addSpecialBadge(draft, "Veiled");
  }
  if (/\(desecrated\)\s*$/iu.test(line)) {
    addSpecialBadge(draft, "Desecrated");
  }
}

function addMod(draft: Draft, line: string, source: number): void {
  const tags = TAGS.exec(line)?.[0] ?? "";
  const implicit = draft.implicitCount > 0;
  draft.implicitCount = Math.max(0, draft.implicitCount - 1);
  recordModBadges(draft, line, tags);
  const text = line.slice(tags.length).replace(MOD_SUFFIX, "").trim();
  if (text !== "") {
    draft.mods.push({
      disabled: tags.includes("{disabled}"),
      kind: modKind(line, tags, implicit),
      rangeText: text,
      rolledText: text,
      source,
      supported: true,
      tags: variantTagsOf(tags),
      text,
    });
  }
}

function propertyValue(key: string, value: string): string {
  if (key === "Quality" && /^\d+$/u.test(value)) {
    return `+${value}%`;
  }
  return value;
}

function formatCatalystQuality(raw: string): string {
  const trimmed = raw.trim();
  if (/^\d+$/u.test(trimmed)) {
    return `+${trimmed}%`;
  }
  return trimmed;
}

function formatCatalyst(name: string | undefined, quality: string | undefined): string | undefined {
  if (name === undefined) {
    return undefined;
  }
  if (quality === undefined || quality === "") {
    return name;
  }
  return `${name} (${formatCatalystQuality(quality)})`;
}

function addCatalystKey(draft: Draft, key: string, value: string): boolean {
  if (key === "Catalyst") {
    const trimmed = value.trim();
    if (trimmed !== "" && trimmed !== "None") {
      draft.catalystName = trimmed;
    }
    return true;
  }
  if (key === "CatalystQuality") {
    draft.catalystQuality = value.trim();
    return true;
  }
  return false;
}

function addRuneKey(draft: Draft, value: string): boolean {
  const trimmed = value.trim();
  if (trimmed !== "" && trimmed !== "None") {
    draft.runes.push(trimmed);
  }
  return true;
}

function addMetadataKey(draft: Draft, key: string, value: string): boolean {
  if (addCatalystKey(draft, key, value)) {
    return true;
  }
  if (key === "Memory Strands" && value.trim() !== "" && value.trim() !== "0") {
    addSpecialBadge(draft, "Memory");
    return true;
  }
  if (key === "Rune") {
    return addRuneKey(draft, value);
  }
  return false;
}

/** Handles a `Key: value` line. Returns false when the line is not an item header line. */
function addKeyValue(draft: Draft, key: string, value: string): boolean {
  if (addMetadataKey(draft, key, value) || addVariantSpec(draft.selection, key, value)) {
    return true;
  }
  if (key === "Implicits") {
    draft.implicitCount = Number(value) || 0;
  } else if (key === "LevelReq") {
    draft.requirements.push(`Level ${value}`);
  } else if (PROPERTY_KEYS.has(key)) {
    draft.properties.push({ label: key, modified: true, value: propertyValue(key, value) });
  } else if (!HIDDEN_KEYS.has(key)) {
    return false;
  }
  return true;
}

function addCatalystHeader(draft: Draft, line: string): boolean {
  const catalystLine = CATALYST_QUALITY_LINE.exec(line);
  if (catalystLine?.groups?.["kind"] === undefined) {
    return false;
  }
  const descriptor = catalystLine.groups["kind"].trim();
  draft.catalystName = CATALYST_BY_DESCRIPTOR[descriptor.toLowerCase()] ?? descriptor;
  draft.catalystQuality = catalystLine.groups["value"]
    ?.replace(/\s*\(augmented\)\s*$/iu, "")
    .trim();
  return true;
}

function addInfluenceHeader(draft: Draft, line: string): boolean {
  const influence = INFLUENCE_LINE.exec(line)?.groups?.["name"];
  if (influence === undefined) {
    return false;
  }
  if (!draft.influences.includes(influence)) {
    draft.influences.push(influence);
  }
  return true;
}

const SPECIAL_MARKER_LINES: readonly (readonly [RegExp, string])[] = [
  [FRACTURED_LINE, "Fractured"],
  [VEILED_AFFIX_LINE, "Veiled"],
  [DESECRATED_AFFIX_LINE, "Desecrated"],
];

function addSpecialMarkerLine(draft: Draft, line: string): boolean {
  const matched = SPECIAL_MARKER_LINES.find(([pattern]) => pattern.test(line));
  if (matched !== undefined) {
    addSpecialBadge(draft, matched[1]);
    return true;
  }
  if (FOIL_LINE.test(line)) {
    draft.isFoil = true;
    return true;
  }
  return false;
}

function addStandaloneHeader(draft: Draft, line: string): boolean {
  if (addInfluenceHeader(draft, line) || addCatalystHeader(draft, line)) {
    return true;
  }
  if (addSpecialMarkerLine(draft, line)) {
    return true;
  }
  if (FLAG_LINES.has(line)) {
    draft.flags.push(line);
    return true;
  }
  return false;
}

function addLine(draft: Draft, { index, text }: BodyLine): void {
  const line = text.trim();
  if (line === "" || SEPARATOR.test(line) || addStandaloneHeader(draft, line)) {
    return;
  }
  const requires = REQUIRES.exec(line);
  if (requires?.groups?.["list"] !== undefined) {
    draft.requirements.push(...requires.groups["list"].split(",").map((part) => part.trim()));
    return;
  }
  const keyValue = KEY_VALUE.exec(line);
  if (!addKeyValue(draft, keyValue?.groups?.["key"] ?? "", keyValue?.groups?.["value"] ?? "")) {
    addMod(draft, line, index);
  }
}

/** The base of an item as the backend resolves it, with the base lines of the variants. */
type ResolvedBase = Pick<ItemCraftState, "base_lines" | "base_name">;

/** A line of the item text and its index in the text. */
interface BodyLine {
  readonly index: number;
  readonly text: string;
}

interface Header {
  readonly artRarity: ItemArtRarity;
  readonly rarity: ItemRarity;
  readonly name: string;
  readonly baseType: string | undefined;
  /** The lines after the name and base lines. */
  readonly body: readonly BodyLine[];
}

/** Splits the rarity line and the name lines from the rest of the text. */
function parseHeader(raw: string): Header {
  const lines = raw.split(/\r?\n/u);
  const rarityIndex = lines.findIndex((line) => parseArtRarity(line) !== undefined);
  const artRarity = parseArtRarity(lines[rarityIndex]) ?? "NORMAL";
  const rarity = toItemRarity(artRarity);
  let nameCount = 2;
  if (rarity === "MAGIC" || rarity === "NORMAL") {
    nameCount = 1;
  }
  // Without a rarity line (index -1) the whole text is the body.
  const afterRarity = lines.slice(rarityIndex + 1);
  const [name = "", baseType = ""] = afterRarity.slice(0, nameCount).map((line) => line.trim());
  return {
    artRarity,
    baseType: baseType || undefined,
    body: afterRarity
      .slice(nameCount)
      .map((line, at) => ({ index: rarityIndex + 1 + nameCount + at, text: line.trim() })),
    name,
    rarity,
  };
}

function addTitleBadges(draft: Draft, name: string, baseType: string | undefined): void {
  if (name.includes("Replica")) {
    addSpecialBadge(draft, "Experimented");
  }
  if (FOULBORN_TITLE.test(name)) {
    addSpecialBadge(draft, "Foulborn");
  }
  if (VESTIGIAL_PREFIX.test(baseType ?? name)) {
    addSpecialBadge(draft, "Vestigial");
  }
}

function collectBadgeMarkers(draft: Draft, mods: readonly DraftMod[]): readonly string[] {
  const markers: string[] = [...draft.influences, ...draft.specialBadges];
  if (mods.some((mod) => mod.kind === "fractured") && !markers.includes("Fractured")) {
    markers.push("Fractured");
  }
  return markers;
}

function resolvedArtRarity(artRarity: ItemArtRarity, isFoil: boolean): ItemArtRarity {
  if (isFoil) {
    return "FOIL";
  }
  return artRarity;
}

/**
 * Applies the resolved base of an item whose variants have different bases. A draft without the
 * base lines is the text of another item.
 */
function withVariantBase(header: Header, base: ResolvedBase | undefined): Header {
  const baseLines = base?.base_lines ?? [];
  const texts = new Set(header.body.map(({ text }) => text));
  if (baseLines.length === 0 || !baseLines.every((line) => texts.has(line))) {
    return header;
  }
  return {
    ...header,
    baseType: base?.base_name,
    body: header.body.filter(({ text }) => !baseLines.includes(text)),
  };
}

function parseItemDraft(header: Header): Draft {
  const draft: Draft = {
    catalystName: undefined,
    catalystQuality: undefined,
    flags: [],
    implicitCount: 0,
    influences: [],
    isFoil: false,
    mods: [],
    properties: [],
    requirements: [],
    runes: [],
    selection: newVariantSelection(),
    specialBadges: [],
  };
  addTitleBadges(draft, header.name, header.baseType);
  for (const line of header.body) {
    addLine(draft, line);
  }
  return draft;
}

/** Modifier text of all variants, for searches in the item catalog. */
function itemModifierText(raw: string): string {
  return parseItemDraft(parseHeader(raw))
    .mods.map((mod) => mod.text)
    .join("\n");
}

/**
 * Parses raw item text. Both the PoB item text and the game copy style work: a separator line
 * starts a new block, and a mod can end with a `(crafted)` style marker or start with
 * `{crafted}` style tags. `base` is the base of the item when the backend knows the text.
 */
function parseItemDisplay(raw: string, base?: ResolvedBase): ItemDisplay {
  const header = withVariantBase(parseHeader(raw), base);
  const { artRarity, baseType, rarity, name } = header;
  const draft = parseItemDraft(header);
  const mods = shownLines(draft.selection, draft.mods);
  return {
    artRarity: resolvedArtRarity(artRarity, draft.isFoil),
    badgeMarkers: collectBadgeMarkers(draft, mods),
    baseType,
    catalyst: formatCatalyst(draft.catalystName, draft.catalystQuality),
    enchants: mods.filter((mod) => mod.kind === "enchant"),
    explicits: mods.filter((mod) => mod.kind !== "enchant" && mod.kind !== "implicit"),
    flags: draft.flags,
    implicits: mods.filter((mod) => mod.kind === "implicit"),
    influences: draft.influences,
    isRunic: RUNIC_BASE_NAME.test(baseType ?? name),
    name,
    properties: draft.properties,
    rarity,
    requirements: draft.requirements,
    runes: draft.runes,
    usage: [],
  };
}

/** The rarity of raw item text. Text without a rarity line is Normal. */
function itemRarity(raw: string): ItemRarity {
  return parseHeader(raw).rarity;
}

export { itemModifierText, itemRarity, parseItemDisplay };
export type { ItemDisplay, ItemMod, ItemProperty, ResolvedBase };
