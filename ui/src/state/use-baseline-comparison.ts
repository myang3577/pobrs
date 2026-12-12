import type { BuildView, Game } from "../backend/types";
import type { BaselineStats } from "../stats/stat-delta";
import { mergedStats } from "../stats/merged-stats";
import { useState } from "react";

/** A pinned snapshot of the calculated stats of a build. */
interface Baseline {
  readonly label: string;
  /** Name of the saved build that the baseline comes from. `undefined` for the active build. */
  readonly savedName: string | undefined;
  readonly game: Game;
  readonly stats: BaselineStats;
}

interface BaselineComparison {
  /** The pinned baseline. `undefined` when none is pinned or it belongs to another game. */
  readonly baseline: Baseline | undefined;
  /** Pins the calculated stats of the active build, replacing any pinned baseline. */
  readonly pin: (build: BuildView) => void;
  /** Pins the calculated stats of the saved build `name`. */
  readonly pinSaved: (build: BuildView, name: string) => void;
  /** Pins the calculated stats of a build from the import box. */
  readonly pinImported: (build: BuildView) => void;
  readonly clear: () => void;
}

function baselineLabel(build: BuildView): string {
  const name = [build.class_name, build.ascend_class_name].filter(Boolean).join(" / ");
  return `${name || "Unknown class"} · Lv ${build.level}`;
}

function toBaselineValue(value: number | null): number {
  // A `null` stat has an unknown kind of non-finite value.
  return value ?? Number.NaN;
}

function snapshotStats(build: BuildView): BaselineStats {
  const stats: Record<string, number> = {};
  for (const [key, value] of Object.entries(mergedStats(build))) {
    stats[key] = toBaselineValue(value);
  }
  return stats;
}

/** Holds the pinned baseline of the stat comparison. A game switch drops it. */
function useBaselineComparison(game: Game): BaselineComparison {
  const [pinned, setPinned] = useState<Baseline>();
  // React renders again at once, so no child sees a baseline of another game.
  if (pinned !== undefined && pinned.game !== game) {
    setPinned(undefined);
  }
  return {
    baseline: pinned,
    clear: () => {
      setPinned(undefined);
    },
    pin: (build) => {
      setPinned({
        game: build.game,
        label: baselineLabel(build),
        savedName: undefined,
        stats: snapshotStats(build),
      });
    },
    pinImported: (build) => {
      setPinned({
        game: build.game,
        label: `Imported comparison · ${baselineLabel(build)}`,
        savedName: undefined,
        stats: snapshotStats(build),
      });
    },
    pinSaved: (build, name) => {
      setPinned({
        game: build.game,
        label: `Saved: ${name} · ${baselineLabel(build)}`,
        savedName: name,
        stats: snapshotStats(build),
      });
    },
  };
}

export { snapshotStats, useBaselineComparison };
export type { BaselineComparison };
