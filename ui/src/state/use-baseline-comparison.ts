// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.

import type { BaselineStats, BaselineValue } from "../stats/stat-delta";
import type { BuildView, Game } from "../backend/types";
import { useState } from "react";

/** A pinned snapshot of the calculated stats of a build. */
interface Baseline {
  readonly label: string;
  readonly game: Game;
  readonly stats: BaselineStats;
}

interface BaselineComparison {
  /** The pinned baseline. `undefined` when none is pinned or it belongs to another game. */
  readonly baseline: Baseline | undefined;
  /** Pins the calculated stats of the build, replacing any pinned baseline. */
  readonly pin: (build: BuildView) => void;
  readonly clear: () => void;
}

function baselineLabel(build: BuildView): string {
  const name = [build.class_name, build.ascend_class_name].filter(Boolean).join(" / ");
  return `${name || "Unknown class"} · Lv ${build.level}`;
}

function toBaselineValue(value: number | null): BaselineValue {
  if (typeof value === "number" && Number.isFinite(value)) {
    return value;
  }
  return "non-finite";
}

function snapshotStats(build: BuildView): BaselineStats {
  const stats: Record<string, BaselineValue> = {};
  for (const [key, value] of Object.entries(build.stats)) {
    stats[key] = toBaselineValue(value);
  }
  for (const key of build.non_finite_stats) {
    stats[key] = "non-finite";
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
      setPinned({ game: build.game, label: baselineLabel(build), stats: snapshotStats(build) });
    },
  };
}

export { snapshotStats, useBaselineComparison };
export type { BaselineComparison };
