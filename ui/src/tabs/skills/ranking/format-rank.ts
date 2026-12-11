// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type {
  Game,
  GemRankEntry,
  GemRankStat,
  GemRankingResult,
  RankGemsInput,
} from "../../../backend/types";
import type { GemFilter } from "../gem-filters";
import { filterGems } from "../gem-filters";

/** Gem tag that a quick filter chip selects. */
type SpecialTag = "awakened" | "exceptional" | "lineage";

/** Requests the gem ranking of one skill group. */
type RankGems = (input: RankGemsInput) => Promise<GemRankingResult>;

/** The ranking command and the build state that its results belong to. */
interface GemRanker {
  readonly game: Game;
  /** Changes with each build edit, so a ranking of an older build never shows. */
  readonly buildRevision: number;
  readonly rank: RankGems;
}

/** Settings of the ranking controls. `level` and `quality` are raw input; empty is default. */
interface RankOptions {
  readonly enabled: boolean;
  readonly stat: GemRankStat;
  readonly special: SpecialTag | undefined;
  readonly level: string;
  readonly quality: string;
}

const INITIAL_RANK_OPTIONS: RankOptions = {
  enabled: false,
  level: "",
  quality: "",
  special: undefined,
  stat: "combined_dps",
};

const RANK_STATS: readonly GemRankStat[] = [
  "combined_dps",
  "hit_dps",
  "full_dps",
  "average_hit",
  "dot",
  "bleed",
  "ignite",
  "poison",
  "ehp",
  "max_hit",
];

const RANK_STAT_LABELS: Readonly<Record<GemRankStat, string>> = {
  average_hit: "Average Hit",
  bleed: "Bleed DPS",
  combined_dps: "Combined DPS",
  dot: "DoT DPS",
  ehp: "Total EHP",
  full_dps: "Full DPS",
  hit_dps: "Hit DPS",
  ignite: "Ignite DPS",
  max_hit: "Max Hit",
  poison: "Poison DPS",
};

const SPECIAL_LABELS: Readonly<Record<SpecialTag, string>> = {
  awakened: "Awakened",
  exceptional: "Exceptional",
  lineage: "Lineage",
};

const SPECIAL_TAGS: Readonly<Record<Game, readonly SpecialTag[]>> = {
  poe1: ["awakened", "exceptional"],
  poe2: ["lineage"],
};

const MAX_RANK_LEVEL = 40;
const MAX_RANK_QUALITY = 30;

/** Suffixes from the smallest unit. */
const COMPACT_UNITS: readonly (readonly [number, string])[] = [
  [1e3, "k"],
  [1e6, "M"],
  [1e9, "B"],
];

/** The text of a value that is not finite. */
const NOT_FINITE = "—";

/** A whole number in `[min, max]`, or `null` (the default) when `raw` is not a number. */
function parseOverride(raw: string, min: number, max: number): number | null {
  const value = Math.trunc(Number(raw));
  if (raw.trim() === "" || !Number.isFinite(value)) {
    return null;
  }
  return Math.min(max, Math.max(min, value));
}

/** The clamped whole-number string in `[min, max]`, or `""` when `raw` is empty or invalid. */
function normalizeOverride(raw: string, min: number, max: number): string {
  const parsed = parseOverride(raw, min, max);
  if (parsed === null) {
    return "";
  }
  return String(parsed);
}

/** The ranking request of the options for a group. */
function rankInput(groupIndex: number, options: RankOptions): RankGemsInput {
  return {
    groupIndex,
    level: parseOverride(options.level, 1, MAX_RANK_LEVEL),
    quality: parseOverride(options.quality, 0, MAX_RANK_QUALITY),
    stat: options.stat,
  };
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

/** Whether `value` shows as `shown` with a minus. A value that shows as zero has none. */
function showsNegative(value: number, shown: string): boolean {
  return value < 0 && !isDisplayedZero(shown);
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

/** A value with one decimal and a k, M, or B suffix: `142.3k`, `-1.5k`, `12.5`, `0`. */
function formatCompact(value: number): string {
  if (!Number.isFinite(value)) {
    return NOT_FINITE;
  }
  const text = compactMagnitude(Math.abs(value));
  if (showsNegative(value, text)) {
    return `-${text}`;
  }
  return text;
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

/**
 * The entries that match the search box, the kind, the color, and the quick filter chip. A chip
 * of the other game does not filter.
 */
function filterRanked(
  entries: readonly GemRankEntry[],
  filter: GemFilter,
  chip: { readonly game: Game; readonly special: SpecialTag | undefined },
): readonly GemRankEntry[] {
  const { game, special } = chip;
  const tag = SPECIAL_TAGS[game].find((each) => each === special);
  const found = new Set(filterGems(entries, filter));
  return entries.filter(
    (entry) => found.has(entry) && (tag === undefined || entry.tags.includes(tag)),
  );
}

export {
  INITIAL_RANK_OPTIONS,
  MAX_RANK_LEVEL,
  MAX_RANK_QUALITY,
  RANK_STATS,
  RANK_STAT_LABELS,
  SPECIAL_LABELS,
  SPECIAL_TAGS,
  deltaDirection,
  filterRanked,
  formatCompact,
  formatRelativeDelta,
  formatSignedDelta,
  normalizeOverride,
  rankInput,
};
export type { RankOptions, RankGems, SpecialTag, GemRanker };
