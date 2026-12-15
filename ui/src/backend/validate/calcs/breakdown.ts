// Tauri IPC payloads serialize Rust `Option::None` as JSON null.

import type {
  BreakdownComponent,
  BreakdownEntry,
  BreakdownModType,
  BreakdownUnit,
  CalcsInspectView,
  CellBreakdown,
  CellBreakdownPart,
  FullDpsSkillRow,
  NonFiniteKind,
  StatBreakdown,
} from "../../types";
import {
  expectArray,
  expectBoolean,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseBooleanMap,
  parseStatMap,
  parseStringArray,
  parseStringMap,
} from "../primitives";
import { parseBreakdownView, parseOptionalTable } from "./breakdown-view";
import { isNonFiniteKind } from "./stat-number";
import { parseSections } from "./sections";
import { parseSkillChoices } from "../gems/choices";

const BREAKDOWN_MOD_TYPES: ReadonlySet<unknown> = new Set([
  "BASE",
  "FLAG",
  "INC",
  "LIST",
  "MAX",
  "MIN",
  "MORE",
  "OVERRIDE",
]);

const BREAKDOWN_UNITS: ReadonlySet<unknown> = new Set([
  "multiplier",
  "number",
  "per_second",
  "percent",
]);

function isBreakdownUnit(value: unknown): value is BreakdownUnit {
  return BREAKDOWN_UNITS.has(value);
}

function isBreakdownModType(value: unknown): value is BreakdownModType {
  return BREAKDOWN_MOD_TYPES.has(value);
}

function parseBreakdownEntry(value: unknown, command: string, index: number): BreakdownEntry {
  const obj = expectRecord(value, command, `entries[${index}]`);
  const modType = obj["mod_type"];
  if (!isBreakdownModType(modType)) {
    throw invalidResponse(command, `expected 'entries[${index}].mod_type' to be a valid mod type`);
  }
  return {
    mod_name: expectString(obj, "mod_name", command),
    mod_type: modType,
    primary: expectBoolean(obj, "primary", command),
    source: expectString(obj, "source", command),
    value: expectNumber(obj, "value", command),
  };
}

/** An older backend sends no `non_finite_stats`. */
/** Validates the `non_finite_stats` of a build view or Calcs inspection. */
function parseNonFiniteStats(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): Readonly<Record<string, NonFiniteKind>> {
  if (obj["non_finite_stats"] === undefined) {
    return {};
  }
  const record = expectRecord(obj["non_finite_stats"], command, "'non_finite_stats'");
  const result: Record<string, NonFiniteKind> = {};
  for (const [stat, kind] of Object.entries(record)) {
    if (!isNonFiniteKind(kind)) {
      throw invalidResponse(
        command,
        `expected 'non_finite_stats.${stat}' to be "inf", "-inf", or "nan"`,
      );
    }
    result[stat] = kind;
  }
  return result;
}

function parseBreakdownComponent(
  value: unknown,
  command: string,
  index: number,
): BreakdownComponent {
  const obj = expectRecord(value, command, `components[${index}]`);
  const { unit } = obj;
  if (!isBreakdownUnit(unit)) {
    throw invalidResponse(command, `expected 'components[${index}].unit' to be a valid unit`);
  }
  return {
    detail: expectNullableString(obj, "detail", command) ?? undefined,
    label: expectString(obj, "label", command),
    unit,
    value: expectNumber(obj, "value", command),
  };
}

const MIN_INDEX = 0;

function expectNonNegativeSafeInteger(
  obj: Readonly<Record<string, unknown>>,
  key: string,
  command: string,
): number {
  const value = obj[key];
  if (typeof value !== "number" || !Number.isSafeInteger(value) || value < MIN_INDEX) {
    throw invalidResponse(command, `expected '${key}' to be a non-negative safe integer`);
  }
  return value;
}

function parseFullDpsSkillRow(value: unknown, command: string, index: number): FullDpsSkillRow {
  const obj = expectRecord(value, command, `full_dps_skills[${index}]`);
  return {
    combined_dps: expectNumber(obj, "combined_dps", command),
    count: expectNumber(obj, "count", command),
    dot_dps: expectNumber(obj, "dot_dps", command),
    group_index: expectNonNegativeSafeInteger(obj, "group_index", command),
    group_label: expectString(obj, "group_label", command),
    hit_dps: expectNumber(obj, "hit_dps", command),
    share_percent: expectNumber(obj, "share_percent", command),
    skill_name: expectString(obj, "skill_name", command),
  };
}

/** Validates the `full_dps_skills` rows of a build view or Calcs inspection. */
function parseFullDpsSkillRows(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): readonly FullDpsSkillRow[] {
  return expectArray(obj, "full_dps_skills", command).map((row, idx) =>
    parseFullDpsSkillRow(row, command, idx),
  );
}

function parseComponents(
  obj: Readonly<Record<string, unknown>>,
  command: string,
): readonly BreakdownComponent[] {
  if (obj["components"] === undefined) {
    return [];
  }
  return expectArray(obj, "components", command).map((component, idx) =>
    parseBreakdownComponent(component, command, idx),
  );
}

/** Validates an optional `StatBreakdown` returned by `get_stat_breakdown`. */
function parseOptionalStatBreakdown(value: unknown, command: string): StatBreakdown | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "response");
  return {
    base_total: expectNumber(obj, "base_total", command),
    components: parseComponents(obj, command),
    entries: expectArray(obj, "entries", command).map((entry, idx) =>
      parseBreakdownEntry(entry, command, idx),
    ),
    final_value: expectNumber(obj, "final_value", command),
    inc_total: expectNumber(obj, "inc_total", command),
    more_mult: expectNumber(obj, "more_mult", command),
    override_value: expectNullableNumber(obj, "override_value", command),
    post_scaling_total: expectNumber(obj, "post_scaling_total", command),
    stat_key: expectString(obj, "stat_key", command),
  };
}

function parseCellPart(value: unknown, command: string): CellBreakdownPart {
  const obj = expectRecord(value, command, "breakdown part");
  const modTable = parseOptionalTable(obj["mod_table"], command);
  return {
    breakdown: parseBreakdownView(obj["breakdown"], command),
    label: expectNullableString(obj, "label", command),
    ...(modTable !== undefined && { mod_table: modTable }),
    mods: expectArray(obj, "mods", command).map((entry, idx) =>
      parseBreakdownEntry(entry, command, idx),
    ),
  };
}

function parseCellBreakdown(value: unknown, command: string): CellBreakdown | undefined {
  if (value === null || value === undefined) {
    return undefined;
  }
  const obj = expectRecord(value, command, "cell_breakdown");
  return {
    label: expectString(obj, "label", command),
    parts: expectArray(obj, "parts", command).map((part) => parseCellPart(part, command)),
  };
}

/** Validates the `CalcsInspectView` returned by `inspect_calcs`. */
function parseCalcsInspectView(value: unknown, command: string): CalcsInspectView {
  const obj = expectRecord(value, command, "response");
  return {
    flags: parseBooleanMap(obj, "flags", command),
    full_dps_skills: parseFullDpsSkillRows(obj, command),
    non_finite_stats: parseNonFiniteStats(obj, command),
    skill_choices: parseSkillChoices(obj, command),
    stats: parseStatMap(obj, "stats", command),
    strings: parseStringMap(obj, "strings", command),
    warnings: parseStringArray(obj, "warnings", command),
    ...parseSections(obj, command),
    cell_breakdown: parseCellBreakdown(obj["cell_breakdown"], command),
  };
}

export {
  parseCalcsInspectView,
  parseCellBreakdown,
  parseFullDpsSkillRows,
  parseNonFiniteStats,
  parseOptionalStatBreakdown,
};
