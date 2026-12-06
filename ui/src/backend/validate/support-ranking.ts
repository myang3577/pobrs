// Zero is the lowest index, level, and quality.

import type { SupportRankEntry, SupportRankStat, SupportRankingResult } from "../types";
import {
  expectArray,
  expectCount,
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
