// Gem browser options and support gem ranking payloads of the Rust commands.

/** Attribute color of a gem. `none` means no single highest requirement. */
type GemColor = "dex" | "int" | "none" | "str";

/** A gem that the gem browser offers. `default_level` is the level that a new gem starts at. */
interface GemOption {
  readonly name: string;
  readonly gem_id: string;
  readonly skill_id: string;
  readonly is_support: boolean;
  readonly color: GemColor;
  readonly default_level: number;
  readonly tags: readonly string[];
}

/** Stat that the support gem ranking compares. */
type SupportRankStat = "combined_dps" | "ehp" | "full_dps" | "hit_dps" | "max_hit";

/** Stat change of adding one compatible support gem to a skill group. */
interface SupportRankEntry {
  readonly gem_id: string;
  readonly skill_id: string;
  readonly name: string;
  readonly color: GemColor;
  /** Gem level of the evaluation. */
  readonly level: number;
  /** Gem quality of the evaluation. */
  readonly quality: number;
  readonly tags: readonly string[];
  /** Finite stat change `after - before`. */
  readonly delta: number;
  /** `delta / before` when the baseline is positive, else `0`. */
  readonly relative_delta: number;
}

/** Compatible supports of one skill group by descending delta. */
interface SupportRankingResult {
  readonly group_index: number;
  readonly stat: SupportRankStat;
  /** Stat value without a new gem, or `0` when the build has no finite value. */
  readonly baseline_value: number;
  readonly entries: readonly SupportRankEntry[];
}

/** Parameters for `rankSupportGems`. `null` uses the default level or quality. */
interface RankSupportGemsInput {
  readonly groupIndex: number;
  readonly stat: SupportRankStat;
  /** Level of every candidate, `1..=40`. `null` uses the natural maximum level of each gem. */
  readonly level: number | null;
  /** Quality of every candidate, `0..=30`. `null` uses quality 0. */
  readonly quality: number | null;
}

export type {
  GemColor,
  GemOption,
  RankSupportGemsInput,
  SupportRankEntry,
  SupportRankStat,
  SupportRankingResult,
};
