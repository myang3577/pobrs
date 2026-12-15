// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { Game, GemRankStat, GemRankingResult, RankGemsInput } from "../../../backend/types";
import type { GemSortField } from "../../../backend/types/gems";
import type { GemVisibility } from "../gem-select/list/gem-search";
import { NEW_TAB_GEM_OPTIONS } from "../options/gem-option-choices";

/** Requests the gem ranking of one gem slot. */
type RankGems = (input: RankGemsInput) => Promise<GemRankingResult>;

/** The ranking command and the build state that its results belong to. */
interface GemRanker {
  readonly game: Game;
  /** Changes with each build edit, so a ranking of an older build never shows. */
  readonly buildRevision: number;
  readonly rank: RankGems;
  /** The Gem Options and the character level, which choose the gems and the ranking. */
  readonly visibility: GemVisibility;
}

/** The Gem Options and character level of a new level 1 build. */
const NEW_TAB_VISIBILITY: GemVisibility = { characterLevel: 1, options: NEW_TAB_GEM_OPTIONS };

/** The ranking stat of each sort field of the Gem Options. */
const SORT_FIELD_STATS: Readonly<Record<GemSortField, GemRankStat>> = {
  AverageDamage: "average_hit",
  BleedDPS: "bleed",
  CombinedDPS: "combined_dps",
  FullDPS: "full_dps",
  IgniteDPS: "ignite",
  TotalDPS: "hit_dps",
  TotalDot: "dot",
  TotalEHP: "ehp",
  TotalPoisonDPS: "poison",
};

/** Suffixes from the smallest unit. */
const COMPACT_UNITS: readonly (readonly [number, string])[] = [
  [1e3, "k"],
  [1e6, "M"],
  [1e9, "B"],
];

/** The text of a value that is not finite. */
const NOT_FINITE = "—";

/** The ranking request of gem slot `gemIndex` of a group, by the stat of the sort field. */
function rankInput(groupIndex: number, gemIndex: number, field: GemSortField): RankGemsInput {
  return { gemIndex, groupIndex, stat: SORT_FIELD_STATS[field] };
}

/** `value` rounded to one decimal. */
function roundTenth(value: number): number {
  return Number(value.toFixed(1));
}

/** A finite, non-negative magnitude with one decimal and a k, M, or B suffix. */
function compactMagnitude(magnitude: number): string {
  let scaled = roundTenth(magnitude);
  let suffix = "";
  // Rounding can reach 1000 of a unit (`999.96`), which shows as 1.0 of the next unit.
  for (const [size, unit] of COMPACT_UNITS) {
    if (scaled < 1000) {
      break;
    }
    scaled = roundTenth(magnitude / size);
    suffix = unit;
  }
  if (suffix === "") {
    return scaled.toString();
  }
  return `${scaled.toFixed(1)}${suffix}`;
}

/** Whether the unsigned formatted number `shown` rounds to zero. */
function isDisplayedZero(shown: string): boolean {
  // A text with a suffix (`1.0k`) is never zero, and `Number` reads it as `NaN`.
  return Number(shown) === 0;
}

/** Sign prefix for a formatted delta. Values that round to zero carry no sign. */
function signOf(value: number, shown: string): string {
  if (isDisplayedZero(shown)) {
    return "";
  }
  if (value < 0) {
    return "-";
  }
  return "+";
}

/** The signed absolute change: `+142.3k`, `-1.2k`, `0`. */
function formatSignedDelta(delta: number): string {
  if (!Number.isFinite(delta)) {
    return NOT_FINITE;
  }
  const text = compactMagnitude(Math.abs(delta));
  return `${signOf(delta, text)}${text}`;
}

/** The signed relative change in percent with one decimal: `+12.5%`, `-3.0%`, `0.0%`. */
function formatRelativeDelta(relative: number): string {
  const percent = relative * 100;
  if (!Number.isFinite(percent)) {
    return NOT_FINITE;
  }
  const text = Math.abs(percent).toFixed(1);
  return `${signOf(percent, text)}${text}%`;
}

/** Badge direction of a formatted delta: positive for `+`, negative for `-`, else neutral. */
function deltaDirection(formatted: string): "negative" | "neutral" | "positive" {
  if (formatted.startsWith("+")) {
    return "positive";
  }
  if (formatted.startsWith("-")) {
    return "negative";
  }
  return "neutral";
}

export { NEW_TAB_VISIBILITY, deltaDirection, formatRelativeDelta, formatSignedDelta, rankInput };
export type { RankGems, GemRanker };
