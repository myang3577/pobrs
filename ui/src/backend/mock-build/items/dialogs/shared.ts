// Shared helpers for mock Enchant, Corrupt, and Add Implicit dialogs.

import type { BuildItemView, BuildView, ItemAffixPreviews } from "../../../types";

const NOT_FOUND = -1;
const NONE = 0;
const NEXT_LINE = 1;

const HELMET_PATTERN = /\b(?:helmet|circlet|mask|crown|hat|helm|hood|casque|cap)\b/iu;
const ARMOUR_PATTERN =
  /\b(?:helmet|circlet|mask|crown|hat|helm|hood|casque|cap|body armour|plate|regalia|robe|cuirass|gloves|gauntlets|boots|greaves)\b/iu;
const SHIELD_PATTERN = /\b(?:shield|buckler|targe)\b/iu;
const LOCKED_PATTERN = /^implicit modifiers cannot be changed$/imu;

interface ImplicitSections {
  readonly header: string[];
  readonly implicits: string[];
  readonly rest: string[];
}

function findItem(build: BuildView, itemId: number): BuildItemView {
  const found = build.all_items.find((entry) => entry.id === itemId);
  if (found === undefined) {
    throw new Error(`item ${itemId} not found`);
  }
  return found;
}

function splitImplicitSections(raw: string): ImplicitSections {
  const lines = raw.split("\n");
  const idx = lines.findIndex((line) => line.trim().startsWith("Implicits:"));
  if (idx === NOT_FOUND) {
    return { header: lines, implicits: [], rest: [] };
  }
  const rawCount = Number(lines[idx]?.trim().slice("Implicits:".length).trim() ?? NONE);
  let safeCount = NONE;
  if (Number.isFinite(rawCount) && rawCount > NONE) {
    safeCount = rawCount;
  }
  const firstImplicit = idx + NEXT_LINE;
  return {
    header: lines.slice(NONE, idx),
    implicits: lines.slice(firstImplicit, firstImplicit + safeCount),
    rest: lines.slice(firstImplicit + safeCount),
  };
}

function joinImplicitSections(
  header: readonly string[],
  implicits: readonly string[],
  rest: readonly string[],
): string {
  return [...header, `Implicits: ${implicits.length}`, ...implicits, ...rest].join("\n");
}

function isEnchantLine(line: string): boolean {
  return line.includes("{crafted}") || line.includes("{enchant}");
}

function mockPreviews(
  build: BuildView,
  itemId: number,
  texts: readonly (string | null)[],
): ItemAffixPreviews {
  const item = findItem(build, itemId);
  return { slot: item.equipped_slot, texts };
}

export {
  ARMOUR_PATTERN,
  HELMET_PATTERN,
  LOCKED_PATTERN,
  SHIELD_PATTERN,
  findItem,
  isEnchantLine,
  joinImplicitSections,
  mockPreviews,
  splitImplicitSections,
};
