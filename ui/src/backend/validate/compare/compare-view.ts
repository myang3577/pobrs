// Runtime validation of the payloads of the Compare tab commands.

// Tauri IPC payloads serialize Rust `Option::None` as JSON null.
/* oxlint-disable unicorn/no-null */

import type {
  ComparePowerCategory,
  ComparePowerReport,
  ComparePowerRow,
  ComparedBuilds,
} from "../../types";
import {
  expectArray,
  expectNullableNumber,
  expectNullableString,
  expectNumber,
  expectRecord,
  expectString,
  invalidResponse,
  parseStringArray,
} from "../primitives";
import { parseBuildDiff } from ".";
import { parseBuildView } from "../build-view";

const CATEGORIES: ReadonlySet<string> = new Set<ComparePowerCategory>([
  "config",
  "item",
  "skill_gem",
  "support_gem",
  "tree",
]);

function isCategory(value: unknown): value is ComparePowerCategory {
  return typeof value === "string" && CATEGORIES.has(value);
}

/** The compared builds of `get_compare_view` and of each command that changes them. */
function parseComparedBuilds(value: unknown, command: string): ComparedBuilds {
  const obj = expectRecord(value, command, "response");
  const { build, diff } = obj;
  const labels = parseStringArray(obj, "labels", command);
  const active = expectNullableNumber(obj, "active", command);
  if (build === null || diff === null) {
    return { active, build: null, diff: null, labels };
  }
  return {
    active,
    build: parseBuildView(build, command),
    diff: parseBuildDiff(diff, command),
    labels,
  };
}

function parseRow(value: unknown, command: string): ComparePowerRow {
  const obj = expectRecord(value, command, "'rows'");
  const { category } = obj;
  if (!isCategory(category)) {
    throw invalidResponse(command, "expected a compare power category");
  }
  return {
    category,
    impact: expectNumber(obj, "impact", command),
    item_id: expectNullableNumber(obj, "item_id", command),
    name: expectString(obj, "name", command),
    node_id: expectNullableNumber(obj, "node_id", command),
    per_point: expectNullableNumber(obj, "per_point", command),
    percent: expectNumber(obj, "percent", command),
    points: expectNullableNumber(obj, "points", command),
    rarity: expectNullableString(obj, "rarity", command),
  };
}

function parseComparePowerReport(value: unknown, command: string): ComparePowerReport {
  const obj = expectRecord(value, command, "response");
  return {
    rows: expectArray(obj, "rows", command).map((row) => parseRow(row, command)),
    stat: expectString(obj, "stat", command),
  };
}

/** The cell IDs of `compare_calcs_differences`. */
function parseCalcsDifferences(value: unknown, command: string): readonly string[] {
  return parseStringArray({ cells: value }, "cells", command);
}

export { parseCalcsDifferences, parseComparePowerReport, parseComparedBuilds };
export { parseTreeSpecDiff } from ".";
