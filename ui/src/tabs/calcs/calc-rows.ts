// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { BaselineStats, StatDelta } from "../../stats/stat-delta";
import type { BuildView, StatMap } from "../../backend/types";
import { formatStatDelta, statDelta } from "../../stats/stat-delta";

type SortKey = "name" | "type" | "value";

interface CalcRow {
  readonly name: string;
  readonly type: "flag" | "number" | "text";
  readonly value: string;
  readonly sortValue: number | string;
  /** The change against the pinned baseline. Only a changed number has one. */
  readonly delta?: StatDelta;
}

interface SortState {
  readonly key: SortKey;
  readonly descending: boolean;
}

/** Groups digits and keeps up to four decimals. A missing value shows as a dash. */
function formatNumber(value: number | null): string {
  if (value === null) {
    return "—";
  }
  return value.toLocaleString("en-US", { maximumFractionDigits: 4 });
}

function numberRow(name: string, value: number | null, delta?: StatDelta): CalcRow {
  return {
    ...(delta !== undefined && { delta }),
    name,
    sortValue: value ?? Number.NEGATIVE_INFINITY,
    type: "number",
    value: formatNumber(value),
  };
}

/** A stat that is `NaN` or infinite. It has no number to sort by, so it sorts last. */
function nonFiniteRow(name: string, delta?: StatDelta): CalcRow {
  return {
    ...(delta !== undefined && { delta }),
    name,
    sortValue: Number.POSITIVE_INFINITY,
    type: "number",
    value: "∞",
  };
}

function flagRow(name: string, value: boolean): CalcRow {
  return { name, sortValue: String(value), type: "flag", value: String(value) };
}

function textRow(name: string, value: string): CalcRow {
  return { name, sortValue: value, type: "text", value };
}

function removedBaselineRows(build: BuildView, baseline?: BaselineStats): CalcRow[] {
  if (baseline === undefined) {
    return [];
  }
  const rows: CalcRow[] = [];
  for (const [name, previous] of Object.entries(baseline)) {
    const present = Object.hasOwn(build.stats, name) || build.non_finite_stats.includes(name);
    if (!present && typeof previous === "number") {
      const delta = formatStatDelta(0, previous);
      if (delta.direction !== "neutral") {
        // Removed stat has no current value; formatNumber renders null as "—".
        // oxlint-disable-next-line unicorn/no-null
        rows.push(numberRow(name, null, delta));
      }
    }
  }
  return rows;
}

/**
 * Rows for every emitted stat, flag, and string. Stats removed since the baseline are only listed
 * with `includeRemoved`, so the full table shows the current build alone.
 */
function calcRows(
  build: BuildView | undefined,
  baseline?: BaselineStats,
  includeRemoved = false,
): CalcRow[] {
  if (build === undefined) {
    return [];
  }
  // The IPC lists non-finite stats by name. `statDelta` reads them as `null`.
  const stats: StatMap = {
    ...build.stats,
    // oxlint-disable-next-line unicorn/no-null
    ...Object.fromEntries(build.non_finite_stats.map((name) => [name, null])),
  };
  let removed: CalcRow[] = [];
  if (includeRemoved) {
    removed = removedBaselineRows(build, baseline);
  }
  return [
    ...Object.entries(build.stats).map(([name, value]) =>
      numberRow(name, value, statDelta(stats, baseline, name)),
    ),
    ...build.non_finite_stats.map((name) => nonFiniteRow(name, statDelta(stats, baseline, name))),
    ...removed,
    ...Object.entries(build.flags).map(([name, value]) => flagRow(name, value)),
    ...Object.entries(build.strings).map(([name, value]) => textRow(name, value)),
  ];
}

function compareNumbers(left: number, right: number): number {
  if (left < right) {
    return -1;
  }
  if (left > right) {
    return 1;
  }
  return 0;
}

function compareRows(left: CalcRow, right: CalcRow, key: SortKey): number {
  if (key !== "value") {
    return left[key].localeCompare(right[key]);
  }
  if (typeof left.sortValue === "number" && typeof right.sortValue === "number") {
    return compareNumbers(left.sortValue, right.sortValue);
  }
  return String(left.sortValue).localeCompare(String(right.sortValue));
}

function matchesQuery(row: CalcRow, query: string): boolean {
  const needle = query.trim().toLowerCase();
  return needle === "" || `${row.name} ${row.value}`.toLowerCase().includes(needle);
}

function sortSign(sort: SortState): number {
  if (sort.descending) {
    return -1;
  }
  return 1;
}

/** The rows that differ from the baseline. */
function changedRows(rows: readonly CalcRow[]): CalcRow[] {
  return rows.filter((row) => row.delta !== undefined);
}

/** Rows that match the query, in the sort order. */
function visibleCalcRows(rows: readonly CalcRow[], query: string, sort: SortState): CalcRow[] {
  const direction = sortSign(sort);
  return rows
    .filter((row) => matchesQuery(row, query))
    .toSorted((left, right) => compareRows(left, right, sort.key) * direction);
}

export { calcRows, changedRows, visibleCalcRows };
export type { SortKey, SortState };
