// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// The IPC types have null for an absent value.
/* oxlint-disable unicorn/no-null */

import type { Game, StatMap } from "../backend/types";
import type { SidebarRow } from "../backend/types/calcs";
import type { StatFormat } from "./format";
import { formatStat } from "./format";

/** PoB-inspired semantic color token applied to a stat row. */
type StatTone =
  | "chaos"
  | "cold"
  | "es"
  | "fire"
  | "life"
  | "lightning"
  | "mana"
  | "phys"
  | "rage"
  | "spirit"
  | "ward";

interface StatRow {
  /** Canonical stat key used for identity and breakdown lookup. */
  readonly key: string;
  /** Preferred stat key for display value when present, falling back to `key`. */
  readonly valueKey?: string;
  readonly label: string;
  /** Context-aware label resolver for stats whose name depends on skill type. */
  readonly labelFor?: (stats: StatMap) => string;
  readonly format: StatFormat;
  /** Allow compact K / M / B formatting when rendered in compact mode. */
  readonly compact?: boolean;
  /** Stat key of an overcap value shown next to this row. */
  readonly overcapKey?: string;
  /** Stat key of an unreserved pool, shown next to this row when it differs. */
  readonly unreservedKey?: string;
  /** Show only for this game. */
  readonly game?: Game;
  /** Show only when the value is above zero. */
  readonly positiveOnly?: boolean;
  /** Show only when the value is non-zero (positive or negative). */
  readonly nonZeroOnly?: boolean;
  /** Optional visibility predicate evaluated against the full stat map. */
  readonly showWhen?: (stats: StatMap) => boolean;
  /** Mark the row as capped or uncapped by its resistance value. */
  readonly resist?: boolean;
  /** Semantic PoB color tone for this stat. */
  readonly tone?: StatTone;
}

const RESIST_TONES: Readonly<Record<string, StatTone>> = {
  Chaos: "chaos",
  Cold: "cold",
  Fire: "fire",
  Lightning: "lightning",
};

function row(key: string, label: string, format: StatFormat): StatRow {
  return { format, key, label };
}

function resist(name: string): StatRow {
  const base: StatRow = {
    format: "percent",
    key: `${name}Resist`,
    label: `${name} Resistance`,
    overcapKey: `${name}ResistOverCap`,
    resist: true,
  };
  const tone = RESIST_TONES[name];
  if (tone === undefined) {
    return base;
  }
  return { ...base, tone };
}

/** Resolves the active stat key to read from `stats`, preferring `valueKey` when present. */
function resolvedKey(stats: StatMap, stat: StatRow): string {
  if (stat.valueKey !== undefined && typeof stats[stat.valueKey] === "number") {
    return stat.valueKey;
  }
  return stat.key;
}

/** Resolves the displayed label for a row, using `labelFor` when provided. */
function rowLabel(stats: StatMap, stat: StatRow): string {
  if (stat.labelFor !== undefined) {
    return stat.labelFor(stats);
  }
  return stat.label;
}

function isPositive(value: number | null | undefined): value is number {
  return typeof value === "number" && value > 0;
}

function isNonZero(value: number | null | undefined): value is number {
  return typeof value === "number" && Number.isFinite(value) && value !== 0;
}

function isShown(candidate: StatRow, game: Game, stats: StatMap): boolean {
  if ((candidate.game ?? game) !== game) {
    return false;
  }
  if (candidate.showWhen !== undefined && !candidate.showWhen(stats)) {
    return false;
  }
  const value = stats[resolvedKey(stats, candidate)];
  if (candidate.positiveOnly === true) {
    return isPositive(value);
  }
  if (candidate.nonZeroOnly === true) {
    return isNonZero(value);
  }
  return typeof value === "number";
}

/** Rows that the build has a value for, and that apply to the game. */
function visibleRows(rows: readonly StatRow[], game: Game, stats: StatMap): readonly StatRow[] {
  return rows.filter((candidate) => isShown(candidate, game, stats));
}

function shouldCompact(stat: StatRow, compact: boolean): boolean {
  return compact && stat.compact === true;
}

function suffixText(stats: StatMap, stat: StatRow, compact: boolean): string {
  const overcap = stats[stat.overcapKey ?? ""];
  if (typeof overcap === "number" && overcap > 0) {
    return ` (+${formatStat(overcap, "percent")})`;
  }
  const own = stats[resolvedKey(stats, stat)];
  const unreserved = stats[stat.unreservedKey ?? ""];
  if (typeof unreserved === "number" && typeof own === "number" && unreserved !== own) {
    return ` (${formatStat(unreserved, stat.format, shouldCompact(stat, compact))} unreserved)`;
  }
  return "";
}

/** The value of a row, with its overcap or unreserved amount. */
function statText(stats: StatMap, stat: StatRow, compact = false): string {
  const useCompact = shouldCompact(stat, compact);
  const main = formatStat(stats[resolvedKey(stats, stat)], stat.format, useCompact);
  return `${main}${suffixText(stats, stat, compact)}`;
}

/** Full exact text for a tooltip when compact formatting shortened the displayed value. */
function statTooltip(stats: StatMap, stat: StatRow, compact = false): string | undefined {
  if (!shouldCompact(stat, compact)) {
    return undefined;
  }
  const displayed = statText(stats, stat, true);
  const exact = statText(stats, stat, false);
  if (displayed === exact) {
    return undefined;
  }
  return exact;
}

function isNegativeNumber(value: number | null | undefined): boolean {
  return typeof value === "number" && Number.isFinite(value) && value < 0;
}

/** Whether the stat's displayed value or unreserved pool is negative. */
function isNegativeStat(stats: StatMap, stat: StatRow): boolean {
  if (isNegativeNumber(stats[resolvedKey(stats, stat)])) {
    return true;
  }
  return stat.unreservedKey !== undefined && isNegativeNumber(stats[stat.unreservedKey]);
}

/** A row of a calcs card as a row of a stat list. */
function sidebarRow(stats: StatMap, stat: StatRow): SidebarRow {
  return {
    breakdown: stat.key,
    color: stat.tone?.toUpperCase() ?? null,
    key: resolvedKey(stats, stat),
    label: rowLabel(stats, stat),
    lower_is_better: false,
    negative: isNegativeStat(stats, stat),
    note: null,
    scale: 1,
    text: statText(stats, stat),
  };
}

export { sidebarRow, resist, row, statText, statTooltip, visibleRows };
export type { StatRow, StatTone };
