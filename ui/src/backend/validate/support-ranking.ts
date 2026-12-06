// Zero is the lowest index, level, and quality.
/* oxlint-disable eslint/no-magic-numbers */

import type { SupportRankEntry, SupportRankStat, SupportRankingResult } from "../types";
import {
  expectArray,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseGemColor,
  parseStringArray,
} from "./primitives";

const RANK_STATS: ReadonlySet<string> = new Set<SupportRankStat>([
  "combined_dps",
  "ehp",
  "full_dps",
  "hit_dps",
  "max_hit",
]);

function isSupportRankStat(value: unknown): value is SupportRankStat {
  return typeof value === "string" && RANK_STATS.has(value);
}

/** A whole number that is zero or more, such as an index, a gem level, or a quality. */
function expectCount(obj: Readonly<Record<string, unknown>>, key: string, command: string): number {
  const value = expectNumber(obj, key, command);
  if (!Number.isInteger(value) || value < 0) {
    throw invalidResponse(command, `expected '${key}' to be a non-negative integer`);
  }
  return value;
}

function parseSupportRankEntry(value: unknown, command: string, index: number): SupportRankEntry {
  const obj = expectRecord(value, command, `entries[${index}]`);
  return {
    color: parseGemColor(obj, command),
    delta: expectNumber(obj, "delta", command),
    gem_id: expectString(obj, "gem_id", command),
    level: expectCount(obj, "level", command),
    name: expectString(obj, "name", command),
    quality: expectCount(obj, "quality", command),
    relative_delta: expectNumber(obj, "relative_delta", command),
    skill_id: expectString(obj, "skill_id", command),
    tags: parseStringArray(obj, "tags", command),
  };
}

/** Validates the response of `rank_support_gems`. */
function parseSupportRankingResult(value: unknown, command: string): SupportRankingResult {
  const obj = expectRecord(value, command, "response");
  const { stat } = obj;
  if (!isSupportRankStat(stat)) {
    throw invalidResponse(command, "expected 'stat' to be a support rank stat");
  }
  return {
    baseline_value: expectNumber(obj, "baseline_value", command),
    entries: expectArray(obj, "entries", command).map((entry, idx) =>
      parseSupportRankEntry(entry, command, idx),
    ),
    group_index: expectCount(obj, "group_index", command),
    stat,
  };
}

export { parseSupportRankingResult };
