import type { NodePowerEntry, NodePowerResult, PowerStat } from "../types";
import { expectArray, expectNumber, expectRecord, invalidResponse } from "./primitives";

const POWER_STATS: ReadonlySet<string> = new Set<PowerStat>([
  "combined_dps",
  "dps",
  "ehp",
  "es",
  "full_dps",
  "life",
]);

function isPowerStat(value: unknown): value is PowerStat {
  return typeof value === "string" && POWER_STATS.has(value);
}

function parseNodePowerEntry(value: unknown, command: string, index: number): NodePowerEntry {
  const obj = expectRecord(value, command, `entries[${index}]`);
  return {
    delta: expectNumber(obj, "delta", command),
    node_id: expectNumber(obj, "node_id", command),
    points: expectNumber(obj, "points", command),
  };
}

function parseNodePowerResult(value: unknown, command: string): NodePowerResult {
  const obj = expectRecord(value, command, "response");
  const { stat } = obj;
  if (!isPowerStat(stat)) {
    throw invalidResponse(command, "expected 'stat' to be a power stat");
  }
  return {
    baseline_value: expectNumber(obj, "baseline_value", command),
    entries: expectArray(obj, "entries", command).map((entry, idx) =>
      parseNodePowerEntry(entry, command, idx),
    ),
    max_abs_delta: expectNumber(obj, "max_abs_delta", command),
    stat,
  };
}

export { parseNodePowerResult };
