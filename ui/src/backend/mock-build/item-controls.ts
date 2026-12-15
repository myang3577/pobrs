// Demo fixtures mirror the Rust commands, including null payloads and numeric literals.
/* oxlint-disable eslint/max-lines, eslint/no-magic-numbers, unicorn/no-null */

import type {
  AltVariantControl,
  Game,
  ItemControlsMeta,
  ItemCraftState,
  ItemRollableMod,
  TaggedModLine,
  VariantOption,
} from "../types";
import { itemCapabilitiesOf } from "../../header/item-slots";
import { mockRunes } from "./base-items";
import { mockSocketLimits } from "./items/gear-sockets";
import { parseMockAffixSlots } from "./items/affix-matching";

const DEFAULT_ROLL = 0.5;
const RANGE_PATTERN = /\(-?\d+(?:\.\d+)?--?\d+(?:\.\d+)?\)/u;
const RANGE_TAG_PATTERN = /\{range:(?<val>[^}]+)\}/u;
const VARIANT_TAG_PATTERN = /\{variant:(?<ids>[^}]+)\}/u;

const NON_MOD_PREFIXES: readonly string[] = [
  "Item Class:",
  "Rarity:",
  "Variant:",
  "Selected ",
  "Has Alt ",
  "Has Second Alt ",
  "Sockets:",
  "Rune:",
  "Implicits:",
  "Item Level:",
  "Version:",
  "Base Variant:",
  "Quality:",
  "Catalyst:",
  "CatalystQuality:",
  "Corrupted",
  "Twice Corrupted",
  "Mirrored",
  "Synthesised Item",
  "Crafted:",
  "Prefix:",
  "Suffix:",
];

/** The influences in upstream `itemLib.influenceInfo.all` order. */
const INFLUENCE_NAMES: readonly string[] = [
  "Shaper",
  "Elder",
  "Warlord",
  "Hunter",
  "Crusader",
  "Redeemer",
  "Searing Exarch",
  "Eater of Worlds",
];

const ALT_SLOT_HEADERS: readonly (readonly [number, readonly string[], readonly string[]])[] = [
  [1, ["Has Alt Variant:"], ["Selected Alt Variant:"]],
  [
    2,
    ["Has Second Alt Variant:", "Has Alt Variant Two:"],
    ["Selected Second Alt Variant:", "Selected Alt Variant Two:"],
  ],
  [3, ["Has Alt Variant Three:"], ["Selected Alt Variant Three:"]],
  [4, ["Has Alt Variant Four:"], ["Selected Alt Variant Four:"]],
  [5, ["Has Alt Variant Five:"], ["Selected Alt Variant Five:"]],
];

function stripTags(line: string): string {
  return line.replaceAll(/\{[^}]+\}/gu, "").trim();
}

function isInfluenceLine(trimmed: string): boolean {
  return INFLUENCE_NAMES.some((name) => trimmed === `${name} Item`);
}

function isModCandidate(trimmed: string): boolean {
  if (
    trimmed === "" ||
    trimmed === "--------" ||
    trimmed.includes("{rune}") ||
    isInfluenceLine(trimmed)
  ) {
    return false;
  }
  return !NON_MOD_PREFIXES.some((prefix) => trimmed.startsWith(prefix));
}

function lineMatchesVariant(trimmed: string, selectedVariant: number | null): boolean {
  const match = VARIANT_TAG_PATTERN.exec(trimmed);
  if (match === null || selectedVariant === null) {
    return true;
  }
  const ids = (match.groups?.["ids"] ?? "")
    .split(",")
    .map((part) => Math.trunc(Number(part.trim())))
    .filter((id) => Number.isFinite(id));
  return ids.includes(selectedVariant);
}

function parseRuneEntry(line: string): string | null {
  const value = line.slice("Rune:".length).trim();
  if (value === "" || value === "None") {
    return null;
  }
  return value;
}

function parseSocketsAndRunes(
  game: Game,
  lines: readonly string[],
): {
  readonly compatibleRunes: readonly string[];
  readonly runeSockets: number;
  readonly runes: readonly (string | null)[];
} {
  if (game !== "poe2") {
    return { compatibleRunes: [], runeSockets: 0, runes: [] };
  }
  const runeSockets = lines
    .filter((line) => line.startsWith("Sockets:"))
    .reduce((sum, line) => sum + (line.slice("Sockets:".length).match(/S/gu) ?? []).length, 0);
  const rawRunes = lines
    .filter((line) => line.startsWith("Rune:"))
    .map((line) => parseRuneEntry(line));
  const runes = Array.from({ length: runeSockets }, (_unused, idx) => rawRunes[idx] ?? null);
  let compatibleRunes: readonly string[] = [];
  if (runeSockets > 0) {
    compatibleRunes = mockRunes("poe2").map((rune) => rune.name);
  }
  return { compatibleRunes, runeSockets, runes };
}

function linesForRuneLine(rawLine: string, runeSlot: string): readonly string[] {
  const trimmed = rawLine.trim();
  if (!trimmed.startsWith("Rune:")) {
    return [];
  }
  const name = trimmed.slice("Rune:".length).trim();
  const entry = mockRunes("poe2").find((rune) => rune.name === name);
  const slotEntry = entry?.slots.find((item) => item.slot === runeSlot) ?? entry?.slots[0];
  return slotEntry?.lines ?? [];
}

/** The modifier lines that the runes of a `PoE` 2 item in `slot` give. */
function runeModLines(game: Game, slot: string, raw: string): string[] {
  if (game !== "poe2") {
    return [];
  }
  let runeSlot = "armour";
  if (slot.startsWith("Weapon ")) {
    runeSlot = "weapon";
  }
  return raw.split("\n").flatMap((line) => linesForRuneLine(line, runeSlot));
}

interface ParsedVariants {
  readonly version: AltVariantControl | null;
  readonly altVariants: readonly AltVariantControl[];
  readonly baseVariant: AltVariantControl | null;
  readonly hasAltVariants: boolean;
  readonly hasBaseVariants: boolean;
  readonly selectedVariant: number | null;
  readonly usesVariantGroups: boolean;
  readonly variantOptions: readonly VariantOption[];
}

function parseIntHeader(lines: readonly string[], prefixes: readonly string[]): number | null {
  const line = lines.findLast((entry) => prefixes.some((prefix) => entry.startsWith(prefix)));
  if (line === undefined) {
    return null;
  }
  const colonIdx = line.indexOf(":");
  const parsed = Math.trunc(Number(line.slice(colonIdx + 1).trim()));
  if (Number.isFinite(parsed)) {
    return parsed;
  }
  return null;
}

function parseAltVariants(
  lines: readonly string[],
  variantOptions: readonly VariantOption[],
): readonly AltVariantControl[] {
  const result: AltVariantControl[] = [];
  for (const [slot, enablePrefixes, selectPrefixes] of ALT_SLOT_HEADERS) {
    const enabled = lines.some((line) =>
      enablePrefixes.some(
        (prefix) => line.startsWith(prefix) && line.toLowerCase().includes("true"),
      ),
    );
    if (enabled) {
      result.push({
        options: variantOptions,
        selected: parseIntHeader(lines, selectPrefixes),
        slot,
      });
    }
  }
  return result;
}

function defaultSelected(
  parsed: number | null,
  fallback: number,
  hasOptions: boolean,
): number | null {
  if (parsed !== null) {
    return parsed;
  }
  if (hasOptions) {
    return fallback;
  }
  return null;
}

function parseOptions(lines: readonly string[], header: string): readonly VariantOption[] {
  return lines
    .filter((line) => line.startsWith(header))
    .map((line, idx) => ({ id: idx + 1, label: line.slice(header.length).trim() }));
}

function parseVersion(lines: readonly string[]): AltVariantControl | null {
  const options = parseOptions(lines, "Version:");
  if (options.length < 2) {
    return null;
  }
  const selected = parseIntHeader(lines, ["Selected Version:"]) ?? options.length;
  return { options, selected, slot: 0 };
}

function parseBaseVariant(lines: readonly string[]): AltVariantControl | null {
  const options = parseOptions(lines, "Base Variant:");
  const selected = parseIntHeader(lines, ["Selected Base Variant:"]);
  if (options.length === 0 && selected === null) {
    return null;
  }
  return { options, selected: defaultSelected(selected, 1, options.length > 0), slot: 0 };
}

function parseVariantHeader(lines: readonly string[]): ParsedVariants {
  const variantOptions = parseOptions(lines, "Variant:");
  const selectedVariant = defaultSelected(
    parseIntHeader(lines, ["Selected Variant:"]),
    variantOptions.length,
    variantOptions.length > 0,
  );
  const altVariants = parseAltVariants(lines, variantOptions);
  const baseVariant = parseBaseVariant(lines);
  return {
    altVariants,
    baseVariant,
    hasAltVariants:
      altVariants.length > 0 || lines.some((line) => line.startsWith("Has Alt Variant")),
    hasBaseVariants: baseVariant !== null,
    selectedVariant,
    usesVariantGroups: lines.some(
      (line) => line.startsWith("Version:") || line.includes("{group:"),
    ),
    variantOptions,
    version: parseVersion(lines),
  };
}

function effectiveLineRange(line: string): number {
  const match = RANGE_TAG_PATTERN.exec(line);
  if (match === null) {
    return DEFAULT_ROLL;
  }
  const parsed = Number(match.groups?.["val"]);
  if (Number.isFinite(parsed)) {
    return parsed;
  }
  return DEFAULT_ROLL;
}

function parseRollableMods(
  lines: readonly string[],
  selectedVariant: number | null,
): readonly ItemRollableMod[] {
  const startIdx = lines.findIndex((line) => line.startsWith("Implicits:") || line === "--------");
  if (startIdx === -1) {
    return [];
  }
  const modLines = lines.slice(startIdx + 1).filter((line) => isModCandidate(line));
  const result: ItemRollableMod[] = [];
  for (const [idx, line] of modLines.entries()) {
    const text = stripTags(line);
    if (
      !line.includes("{disabled}") &&
      lineMatchesVariant(line, selectedVariant) &&
      RANGE_PATTERN.test(text)
    ) {
      result.push({
        line_id: idx + 1,
        range: effectiveLineRange(line),
        range_from_value: false,
        text,
        uses_legacy_mod_range: false,
      });
    }
  }
  return result;
}

/** Lightweight mock parser for item variants, rollable lines, and `PoE` 2 rune sockets. */
function parseMockItemControls(game: Game, raw: string): ItemControlsMeta {
  const lines = raw.split("\n").map((line) => line.trim());
  const variants = parseVariantHeader(lines);
  const rollableMods = parseRollableMods(lines, variants.selectedVariant);
  const sockets = parseSocketsAndRunes(game, lines);
  return {
    alt_variants: variants.altVariants,
    base_variant: variants.baseVariant,
    compatible_runes: sockets.compatibleRunes,
    has_alt_variants: variants.hasAltVariants,
    has_base_variants: variants.hasBaseVariants,
    rollable_mods: rollableMods,
    rune_sockets: sockets.runeSockets,
    runes: sockets.runes,
    selected_variant: variants.selectedVariant,
    uses_variant_groups: variants.usesVariantGroups,
    variant_options: variants.variantOptions,
    version: variants.version,
  };
}

function readRarityLine(line: string | undefined): {
  readonly consumed: boolean;
  readonly rarity: string;
} {
  if (line !== undefined && line.startsWith("Rarity:")) {
    const parsed = line.slice("Rarity:".length).trim().toUpperCase();
    if (parsed !== "") {
      return { consumed: true, rarity: parsed };
    }
    return { consumed: true, rarity: "NORMAL" };
  }
  return { consumed: false, rarity: "NORMAL" };
}

function isSeparateBaseLine(rarity: string, candidate: string | undefined): candidate is string {
  const named = rarity === "RARE" || rarity === "UNIQUE" || rarity === "RELIC";
  return (
    named &&
    candidate !== undefined &&
    candidate !== "" &&
    candidate !== "--------" &&
    !NON_MOD_PREFIXES.some((prefix) => candidate.startsWith(prefix)) &&
    !candidate.startsWith("+") &&
    !candidate.startsWith("{")
  );
}

function headerStartOf(lines: readonly string[]): {
  readonly idx: number;
  readonly rarity: string;
} {
  let idx = 0;
  if (lines[idx]?.startsWith("Item Class:") === true) {
    idx += 1;
  }
  const { consumed, rarity } = readRarityLine(lines[idx]);
  if (consumed) {
    idx += 1;
  }
  if (lines[idx] === "--------") {
    idx += 1;
  }
  return { idx, rarity };
}

function parseHeaderIdentity(lines: readonly string[]): {
  readonly baseName: string;
  readonly bodyStart: number;
  readonly name: string;
  readonly rarity: string;
} {
  const { idx, rarity } = headerStartOf(lines);
  const name = lines[idx] ?? "";
  const candidateBase = lines[idx + 1];
  if (isSeparateBaseLine(rarity, candidateBase)) {
    return { baseName: candidateBase, bodyStart: idx + 2, name, rarity };
  }
  return { baseName: name, bodyStart: idx + 1, name, rarity };
}

/** The tag of a modifier line. A crafted line of the implicit block is an enchantment. */
function parseModTag(line: string, isImplicit: boolean): string {
  if (line.includes("{crucible}")) {
    return "crucible";
  }
  if (line.includes("{enchant}") || (isImplicit && line.includes("{crafted}"))) {
    return "enchant";
  }
  for (const tag of ["crafted", "fractured", "custom"]) {
    if (line.includes(`{${tag}}`)) {
      return tag;
    }
  }
  if (line.includes("{implicit}") || isImplicit) {
    return "implicit";
  }
  return "explicit";
}

function parseMockMods(body: readonly string[]): readonly TaggedModLine[] {
  let remainingImplicits = parseIntHeader(body, ["Implicits:"]) ?? 0;
  const mods: TaggedModLine[] = [];
  for (const line of body.filter((entry) => isModCandidate(entry))) {
    const isImplicit = remainingImplicits > 0;
    if (isImplicit) {
      remainingImplicits -= 1;
    }
    const text = stripTags(line);
    if (text !== "") {
      mods.push({ tag: parseModTag(line, isImplicit), text });
    }
  }
  return mods;
}

function parseQualityValue(lines: readonly string[]): number | null {
  const line = lines.findLast((entry) => entry.startsWith("Quality:"));
  if (line === undefined) {
    return null;
  }
  const match = /\d+/u.exec(line.slice("Quality:".length));
  if (match === null) {
    return null;
  }
  return Number(match[0]);
}

function parseAnoints(mods: readonly TaggedModLine[]): readonly string[] {
  return mods
    .map((mod) => mod.text)
    .filter((text) => /^Allocates\s+/iu.test(text) && !text.toLowerCase().includes(" if "))
    .map((text) => text.slice("Allocates ".length).trim());
}

function parseCatalystFields(
  body: readonly string[],
): Pick<ItemCraftState, "catalyst" | "catalyst_quality"> {
  const line = body.findLast((entry) => entry.startsWith("Catalyst:"));
  if (line === undefined) {
    return { catalyst: null, catalyst_quality: null };
  }
  const name = line.slice("Catalyst:".length).trim();
  if (name === "") {
    return { catalyst: null, catalyst_quality: null };
  }
  return { catalyst: name, catalyst_quality: parseIntHeader(body, ["CatalystQuality:"]) ?? 20 };
}

function parsePoe1CraftFields(
  game: Game,
  body: readonly string[],
  baseName: string,
): Pick<ItemCraftState, "catalyst" | "catalyst_quality" | "influences" | "synthesised"> {
  if (game !== "poe1") {
    return { catalyst: null, catalyst_quality: null, influences: [], synthesised: false };
  }
  return {
    ...parseCatalystFields(body),
    influences: INFLUENCE_NAMES.filter((inf) => body.includes(`${inf} Item`)),
    synthesised: body.includes("Synthesised Item") || baseName.startsWith("Synthesised "),
  };
}

function parseSocketsValue(body: readonly string[]): string {
  const line = body.findLast((entry) => entry.startsWith("Sockets:"));
  if (line === undefined) {
    return "";
  }
  return line.slice("Sockets:".length).trim();
}

/** Lightweight mock parser for structured crafting state. */
function parseMockItemCraftState(game: Game, raw: string): ItemCraftState {
  const lines = raw.split("\n").map((line) => line.trim());
  const { baseName, bodyStart, name, rarity } = parseHeaderIdentity(lines);
  const body = lines.slice(bodyStart);
  const mods = parseMockMods(body);
  const twiceCorrupted = game === "poe2" && body.includes("Twice Corrupted");
  const sockets = parseSocketsValue(body);
  return {
    ...parsePoe1CraftFields(game, body, baseName),
    ...itemCapabilitiesOf({ baseName, game, raw, sockets }),
    affix_slots: parseMockAffixSlots(body, rarity, /\bjewel\b/iu.test(baseName)),
    anoints: parseAnoints(mods),
    base_lines: [],
    base_name: baseName,
    cluster: null,
    cluster_notable_positions: [],
    corrupted: twiceCorrupted || body.includes("Corrupted"),
    foulborn: [],
    mirrored: body.includes("Mirrored"),
    mods,
    name,
    quality: parseQualityValue(body),
    rarity,
    socket_limits: mockSocketLimits(game, sockets),
    sockets,
    twice_corrupted: twiceCorrupted,
  };
}

export {
  runeModLines,
  ALT_SLOT_HEADERS,
  INFLUENCE_NAMES,
  RANGE_TAG_PATTERN,
  isModCandidate,
  parseMockItemControls,
  parseMockItemCraftState,
  parseAnoints,
};
