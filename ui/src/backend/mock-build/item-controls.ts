// Demo fixtures mirror the Rust commands, including null payloads and numeric literals.
/* oxlint-disable eslint/no-magic-numbers, unicorn/no-null */

import type { Game, ItemControlsMeta, ItemRollableMod, RuneOption, VariantOption } from "../types";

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
  "Sockets:",
  "Rune:",
  "Implicits:",
  "Item Level:",
  "Version:",
  "Base Variant:",
];

const POE2_RUNES: readonly RuneOption[] = [
  {
    name: "Desert Rune",
    slots: [
      { bonded: [], kind: "Rune", lines: ["+12% to Fire Resistance"], slot: "armour" },
      { bonded: [], kind: "Rune", lines: ["Adds 7 to 11 Fire Damage"], slot: "weapon" },
    ],
  },
  {
    name: "Iron Rune",
    slots: [
      {
        bonded: [],
        kind: "Rune",
        lines: ["20% increased Armour, Evasion and Energy Shield"],
        slot: "armour",
      },
      { bonded: [], kind: "Rune", lines: ["20% increased Physical Damage"], slot: "weapon" },
    ],
  },
  {
    name: "Soul Core of Azcapa",
    slots: [
      {
        bonded: [],
        kind: "SoulCore",
        lines: ["10% increased Rarity of Items found"],
        slot: "armour",
      },
      { bonded: [], kind: "SoulCore", lines: ["+15 to Spirit"], slot: "weapon" },
    ],
  },
  {
    name: "Storm Rune",
    slots: [
      { bonded: [], kind: "Rune", lines: ["+12% to Lightning Resistance"], slot: "armour" },
      { bonded: [], kind: "Rune", lines: ["Adds 1 to 20 Lightning Damage"], slot: "weapon" },
    ],
  },
];

/** Sample `PoE` 2 rune catalog for mock mode; empty for `PoE` 1. */
function mockRunes(game: Game): readonly RuneOption[] {
  if (game !== "poe2") {
    return [];
  }
  return POE2_RUNES;
}

function stripTags(line: string): string {
  return line.replaceAll(/\{[^}]+\}/gu, "").trim();
}

function isModCandidate(trimmed: string): boolean {
  if (trimmed === "" || trimmed === "--------" || trimmed.includes("{rune}")) {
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
    compatibleRunes = POE2_RUNES.map((rune) => rune.name);
  }
  return { compatibleRunes, runeSockets, runes };
}

interface ParsedVariants {
  readonly hasAltVariants: boolean;
  readonly hasBaseVariants: boolean;
  readonly selectedVariant: number | null;
  readonly usesVariantGroups: boolean;
  readonly variantOptions: readonly VariantOption[];
}

function parseVariantHeader(lines: readonly string[]): ParsedVariants {
  const variantOptions = lines
    .filter((line) => line.startsWith("Variant:"))
    .map((line, idx) => ({ id: idx + 1, label: line.slice("Variant:".length).trim() }));
  const selectedLine = lines.findLast((line) => line.startsWith("Selected Variant:"));
  let selectedVariant: number | null = null;
  if (selectedLine !== undefined) {
    const parsed = Math.trunc(Number(selectedLine.slice("Selected Variant:".length).trim()));
    if (Number.isFinite(parsed)) {
      selectedVariant = parsed;
    }
  }
  if (selectedVariant === null && variantOptions.length > 0) {
    selectedVariant = variantOptions.length;
  }
  return {
    hasAltVariants: lines.some((line) => line.startsWith("Has Alt Variant")),
    hasBaseVariants: lines.some((line) => line.startsWith("Base Variant:")),
    selectedVariant,
    usesVariantGroups: lines.some(
      (line) => line.startsWith("Version:") || line.includes("{group:"),
    ),
    variantOptions,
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
    compatible_runes: sockets.compatibleRunes,
    has_alt_variants: variants.hasAltVariants,
    has_base_variants: variants.hasBaseVariants,
    rollable_mods: rollableMods,
    rune_sockets: sockets.runeSockets,
    runes: sockets.runes,
    selected_variant: variants.selectedVariant,
    uses_variant_groups: variants.usesVariantGroups,
    variant_options: variants.variantOptions,
  };
}

export { RANGE_TAG_PATTERN, isModCandidate, mockRunes, parseMockItemControls };
