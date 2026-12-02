// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { Game, StatMap } from "../backend/types";
import type { StatFormat } from "./format";
import { formatStat } from "./format";

/** A resistance counts as capped from this value, unless the build emits its own maximum. */
const DEFAULT_RESIST_CAP = 75;

interface StatRow {
  readonly key: string;
  readonly label: string;
  readonly format: StatFormat;
  /** Stat key of an overcap value shown next to this row. */
  readonly overcapKey?: string;
  /** Stat key of an unreserved pool, shown next to this row when it differs. */
  readonly unreservedKey?: string;
  /** Further stat keys shown after `key`, separated by slashes. */
  readonly joinKeys?: readonly string[];
  /** Tooltip that names each joined value. */
  readonly joinLegend?: string;
  /** Show only for this game. */
  readonly game?: Game;
  /** Show only when the value is above zero. */
  readonly positiveOnly?: boolean;
  /** Mark the row as capped or uncapped by its resistance value. */
  readonly resist?: boolean;
}

function row(key: string, label: string, format: StatFormat): StatRow {
  return { format, key, label };
}

function resist(name: string): StatRow {
  return {
    format: "percent",
    key: `${name}Resist`,
    label: `${name} Resistance`,
    overcapKey: `${name}ResistOverCap`,
    resist: true,
  };
}

function isPositive(value: number | null | undefined): value is number {
  return typeof value === "number" && value > 0;
}

function isShown(candidate: StatRow, game: Game, stats: StatMap): boolean {
  if ((candidate.game ?? game) !== game) {
    return false;
  }
  const value = stats[candidate.key];
  if (candidate.positiveOnly === true) {
    return isPositive(value);
  }
  return typeof value === "number";
}

/** Rows that the build has a value for, and that apply to the game. */
function visibleRows(rows: readonly StatRow[], game: Game, stats: StatMap): readonly StatRow[] {
  return rows.filter((candidate) => isShown(candidate, game, stats));
}

function mainText(stats: StatMap, stat: StatRow): string {
  const keys = [stat.key, ...(stat.joinKeys ?? [])];
  return keys.map((key) => formatStat(stats[key], stat.format)).join(" / ");
}

function suffixText(stats: StatMap, stat: StatRow): string {
  const overcap = stats[stat.overcapKey ?? ""];
  if (typeof overcap === "number" && overcap > 0) {
    return ` (+${formatStat(overcap, "percent")})`;
  }
  const own = stats[stat.key];
  const unreserved = stats[stat.unreservedKey ?? ""];
  if (typeof unreserved === "number" && typeof own === "number" && unreserved !== own) {
    return ` (${formatStat(unreserved, stat.format)} unreserved)`;
  }
  return "";
}

/** The value of a row, with its overcap or unreserved amount. */
function statText(stats: StatMap, stat: StatRow): string {
  return `${mainText(stats, stat)}${suffixText(stats, stat)}`;
}

/** Whether a resistance reaches its cap. Other rows have no state. */
function capState(stats: StatMap, stat: StatRow): "capped" | "uncapped" | undefined {
  if (stat.resist !== true) {
    return undefined;
  }
  const value = stats[stat.key];
  const cap = stats[`${stat.key}Max`] ?? DEFAULT_RESIST_CAP;
  if (typeof value === "number" && value >= cap) {
    return "capped";
  }
  return "uncapped";
}

export { capState, resist, row, statText, visibleRows };
export type { StatRow };
