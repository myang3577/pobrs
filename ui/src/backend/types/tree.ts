// Tauri payloads serialize Rust Option::None as JSON null.

import type { PowerStat } from "./index";

/** Stat change from anointing or instilling one passive tree notable. */
interface AnointRankEntry {
  readonly node_id: number;
  readonly name: string;
  readonly stats: readonly string[];
  readonly recipe: readonly string[];
  readonly delta: number;
  readonly relative_delta: number | null;
}

/** Ranking of direct-notable anoints or instills for one compared stat. */
interface AnointRankResult {
  readonly stat: PowerStat;
  readonly baseline_value: number;
  readonly current_anoint: string | null;
  readonly used_recipe_filter: boolean;
  readonly entries: readonly AnointRankEntry[];
}

/** Parameters for `rankAnoints`. */
interface RankAnointsInput {
  readonly stat: PowerStat;
  readonly query?: string | null | undefined;
}

export type { AnointRankEntry, AnointRankResult, RankAnointsInput };
