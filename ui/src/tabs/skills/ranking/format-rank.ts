// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Tauri payloads use null for Option::None.
/* oxlint-disable unicorn/no-null */

import type {
  Game,
  RankSupportGemsInput,
  SupportRankEntry,
  SupportRankStat,
  SupportRankingResult,
} from "../../../backend/types";
import type { GemFilter } from "../gem-filters";
import { matchesSearch } from "../gem-filters";

/** Gem tag that a quick filter chip selects. */
type SpecialTag = "awakened" | "exceptional" | "lineage";

/** Requests the support ranking of one skill group. */
type RankSupportGems = (input: RankSupportGemsInput) => Promise<SupportRankingResult>;

/** The ranking command and the build state that its results belong to. */
interface SupportRanker {
  readonly game: Game;
  /** Changes with each build edit, so a ranking of an older build never shows. */
  readonly buildRevision: number;
  readonly rank: RankSupportGems;
}

/** Settings of the ranking controls. `level` and `quality` are raw input; empty is default. */
interface RankOptions {
  readonly enabled: boolean;
  readonly stat: SupportRankStat;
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

const RANK_STATS: readonly SupportRankStat[] = [
  "combined_dps",
  "hit_dps",
  "full_dps",
  "ehp",
  "max_hit",
];

const RANK_STAT_LABELS: Readonly<Record<SupportRankStat, string>> = {
  combined_dps: "Combined DPS",
  ehp: "Total EHP",
  full_dps: "Full DPS",
  hit_dps: "Hit DPS",
  max_hit: "Max Hit",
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

const COMPACT_UNITS: readonly (readonly [number, string])[] = [
  [1e9, "B"],
  [1e6, "M"],
  [1e3, "k"],
];

/** A whole number in `[min, max]`, or `null` (the default) when `raw` is not a number. */
function parseOverride(raw: string, min: number, max: number): number | null {
  const value = Math.trunc(Number(raw));
  if (raw.trim() === "" || !Number.isFinite(value)) {
    return null;
  }
  return Math.min(max, Math.max(min, value));
}

/** The ranking request of the options for a group. */
function rankInput(groupIndex: number, options: RankOptions): RankSupportGemsInput {
  return {
    groupIndex,
    level: parseOverride(options.level, 1, MAX_RANK_LEVEL),
    quality: parseOverride(options.quality, 0, MAX_RANK_QUALITY),
    stat: options.stat,
  };
}

function signOf(value: number): string {
  if (value < 0) {
    return "-";
  }
  return "+";
}

/** A non-negative value with one decimal and a k, M, or B suffix: `142.3k`, `12.5`, `0`. */
function formatCompact(value: number): string {
  const unit = COMPACT_UNITS.find(([size]) => value >= size);
  if (unit === undefined) {
    return Number(value.toFixed(1)).toString();
  }
  const [size, suffix] = unit;
  return `${(value / size).toFixed(1)}${suffix}`;
}

/** The signed absolute change: `+142.3k`, `-1.2k`, `+0`. */
function formatSignedDelta(delta: number): string {
  return `${signOf(delta)}${formatCompact(Math.abs(delta))}`;
}

/** The signed relative change in percent with one decimal: `+12.5%`, `-3.0%`. */
function formatRelativeDelta(relative: number): string {
  return `${signOf(relative)}${Math.abs(relative * 100).toFixed(1)}%`;
}

/** Badge direction of a change, as in the stat delta badges. */
function deltaDirection(delta: number): "negative" | "neutral" | "positive" {
  if (delta > 0) {
    return "positive";
  }
  if (delta < 0) {
    return "negative";
  }
  return "neutral";
}

/** The entries that match the search box, the color, and the quick filter chip. */
function filterRanked(
  entries: readonly SupportRankEntry[],
  filter: GemFilter,
  special: SpecialTag | undefined,
): readonly SupportRankEntry[] {
  return entries.filter(
    (entry) =>
      matchesSearch(entry, filter) && (special === undefined || entry.tags.includes(special)),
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
  rankInput,
};
export type { RankOptions, RankSupportGems, SpecialTag, SupportRanker };
