// Validators of the gem tooltip, gem ranking, chosen gem level, and skill group weapon set
// Payloads.

// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  FixedWeaponSets,
  GemCorruption,
  GemLineStyle,
  GemTextColor,
  GemTextSpan,
  GemTooltip,
  GemTooltipLine,
  GroupSource,
  GroupWeaponSets,
  SkillWeaponSets,
  VaalSkill,
} from "../../types/gems";
import type { GemRankEntry, GemRankStat, GemRankingResult } from "../../types";
import {
  expectArray,
  expectBoolean,
  expectCount,
  expectNullableNumber,
  expectNullableString,
  expectRecord,
  expectString,
  invalidResponse,
  parseGemColor,
} from "../primitives";
import type { JsonObject } from "../primitives";

const RANK_STATS: ReadonlySet<string> = new Set<GemRankStat>([
  "average_hit",
  "bleed",
  "combined_dps",
  "dot",
  "ehp",
  "full_dps",
  "hit_dps",
  "ignite",
  "max_hit",
  "poison",
]);

function isGemRankStat(value: unknown): value is GemRankStat {
  return typeof value === "string" && RANK_STATS.has(value);
}

function parseGemRankEntry(value: unknown, command: string, index: number): GemRankEntry {
  const obj = expectRecord(value, command, `entries[${index}]`);
  return {
    delta: expectNullableNumber(obj, "delta", command),
    gem_id: expectString(obj, "gem_id", command),
    is_support: expectBoolean(obj, "is_support", command),
    name: expectString(obj, "name", command),
  };
}

/** Validates the response of `rank_gems`. */
function parseGemRankingResult(value: unknown, command: string): GemRankingResult {
  const obj = expectRecord(value, command, "response");
  const { stat } = obj;
  if (!isGemRankStat(stat)) {
    throw invalidResponse(command, "expected 'stat' to be a gem rank stat");
  }
  return {
    entries: expectArray(obj, "entries", command).map((entry, idx) =>
      parseGemRankEntry(entry, command, idx),
    ),
    gem_index: expectCount(obj, "gem_index", command),
    group_index: expectCount(obj, "group_index", command),
    stat,
  };
}

interface RecordField {
  readonly command: string;
  readonly key: string;
}

/** Validates each record of an array field with `parse`. */
function parseRecords<TItem>(
  obj: JsonObject,
  field: RecordField,
  parse: (entry: JsonObject, command: string) => TItem,
): readonly TItem[] {
  return expectArray(obj, field.key, field.command).map((entry, idx) =>
    parse(expectRecord(entry, field.command, `${field.key}[${idx}]`), field.command),
  );
}

const LINE_STYLES: readonly GemLineStyle[] = ["body", "italic", "separator", "title"];

const TEXT_COLORS: readonly GemTextColor[] = [
  "description",
  "gem",
  "label",
  "magic",
  "negative",
  "normal",
  "tip",
  "unique",
  "unsupported",
  "warning",
];

function parseSpan(value: unknown, command: string, path: string): GemTextSpan {
  const obj = expectRecord(value, command, path);
  const color = TEXT_COLORS.find((each) => each === obj["color"]);
  if (color === undefined) {
    throw invalidResponse(command, `expected '${path}.color' to be a text color`);
  }
  return { color, text: expectString(obj, "text", command) };
}

function parseLines(obj: JsonObject, key: string, command: string): readonly GemTooltipLine[] {
  return expectArray(obj, key, command).map((entry, index) => {
    const path = `${key}[${index}]`;
    const line = expectRecord(entry, command, path);
    const style = LINE_STYLES.find((each) => each === line["style"]);
    if (style === undefined) {
      throw invalidResponse(command, `expected '${path}.style' to be a line style`);
    }
    const spans = expectArray(line, "spans", command).map((span, spanIndex) =>
      parseSpan(span, command, `${path}.spans[${spanIndex}]`),
    );
    return { spans, style };
  });
}

/** Validates the response of `get_gem_tooltip`. */
function parseGemTooltip(value: unknown, command: string): GemTooltip {
  const obj = expectRecord(value, command, "response");
  return {
    color: parseGemColor(obj, command),
    gem_id: expectNullableString(obj, "gem_id", command),
    lines: parseLines(obj, "lines", command),
    name: expectString(obj, "name", command),
    quality_lines: parseLines(obj, "quality_lines", command),
    skill_id: expectString(obj, "skill_id", command),
  };
}

const WEAPON_SET_VALID_LENGTH = 3;

function parseSkillWeaponSets(value: unknown, command: string): SkillWeaponSets {
  const obj = expectRecord(value, command, "weapon_sets.sets");
  return {
    set1: expectBoolean(obj, "set1", command),
    set2: expectBoolean(obj, "set2", command),
    set3: expectBoolean(obj, "set3", command),
  };
}

function parseFixedWeaponSets(value: unknown, command: string): FixedWeaponSets | null {
  if (
    value === null ||
    value === "default_attack" ||
    value === "item" ||
    value === "reserves_in_all_sets"
  ) {
    return value;
  }
  throw invalidResponse(command, "expected 'weapon_sets.fixed' to be a known reason or null");
}

function parseValidWeaponSets(
  obj: JsonObject,
  command: string,
): readonly [boolean, boolean, boolean] {
  const raw = expectArray(obj, "valid", command);
  if (raw.length !== WEAPON_SET_VALID_LENGTH) {
    throw invalidResponse(command, "expected 'weapon_sets.valid' to have 3 entries");
  }
  const [first = true, second = true, third = true] = raw.map((entry, idx) =>
    expectBoolean({ entry }, "entry", `${command}.weapon_sets.valid[${idx}]`),
  );
  return [first, second, third];
}

function parseGroupWeaponSets(value: unknown, command: string): GroupWeaponSets | null {
  if (value === null || value === undefined) {
    return null;
  }
  const obj = expectRecord(value, command, "weapon_sets");
  return {
    count: expectCount(obj, "count", command),
    fixed: parseFixedWeaponSets(obj["fixed"], command),
    sets: parseSkillWeaponSets(obj["sets"], command),
    valid: parseValidWeaponSets(obj, command),
  };
}

const CORRUPTIONS: readonly GemCorruption[] = ["corrupted", "level_down", "level_up", "none"];

/** Validates the corruption of a gem. `null` for a gem that cannot have one. */
function parseGemCorruption(value: unknown, command: string): GemCorruption | null {
  if (value === null) {
    return null;
  }
  const corruption = CORRUPTIONS.find((entry) => entry === value);
  if (corruption === undefined) {
    throw invalidResponse(command, "expected 'corruption' to be a gem corruption or null");
  }
  return corruption;
}

/** Validates the skills of a Vaal gem. */
function parseVaalSkills(obj: JsonObject, command: string): readonly VaalSkill[] {
  return parseRecords(obj, { command, key: "vaal_skills" }, (skill) => ({
    enabled: expectBoolean(skill, "enabled", command),
    name: expectString(skill, "name", command),
  }));
}

/** Validates what grants a skill group. `null` for a group of the user. */
function parseGroupSource(value: unknown, command: string): GroupSource | null {
  if (value === null) {
    return null;
  }
  const obj = expectRecord(value, command, "granted_by");
  return {
    name: expectString(obj, "name", command),
  };
}

/** The lowest gem level. */
const MIN_GEM_LEVEL = 1;

/** Validates the level of a chosen gem (`get_chosen_gem_level`): a whole number of 1 or more. */
function parseGemLevel(value: unknown, command: string): number {
  if (typeof value !== "number" || !Number.isInteger(value) || value < MIN_GEM_LEVEL) {
    throw invalidResponse(command, "expected a gem level of 1 or more");
  }
  return value;
}

export {
  parseGemCorruption,
  parseGemLevel,
  parseGemTooltip,
  parseGroupSource,
  parseGroupWeaponSets,
  parseGemRankingResult,
  parseVaalSkills,
};
