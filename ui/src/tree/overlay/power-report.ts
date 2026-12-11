// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { NodePowerEntry, NodePowerResult, PowerStat, TreeNodeView } from "../../backend/types";
import { formatRelativeDelta } from "../../tabs/skills/ranking/format-rank";
import { powerScore } from "../draw/node-power";

/** Column that orders the power report. */
type PowerReportSort = "per_point" | "points" | "total";

/** The power report drawer: its heatmap result and the actions of its rows. */
interface PowerReportState {
  /** The compared stat. `undefined` when the heatmap is off. */
  readonly stat: PowerStat | undefined;
  /** Whether the heatmap of `stat` is calculating. */
  readonly loading: boolean;
  /** Message of the failed calculation. Empty when none failed. */
  readonly error: string;
  /** The heatmap result. `undefined` while it loads, after it failed, or when it is off. */
  readonly result: NodePowerResult | undefined;
  readonly nodeById: ReadonlyMap<number, TreeNodeView>;
  /** The node that a row click focused last. */
  readonly focusedId: number | undefined;
  /** Centers the canvas on the node of a clicked row and focuses it. */
  readonly onSelect: (node: TreeNodeView) => void;
  /** Previews the path to the node of a hovered row. */
  readonly onHover: (nodeId: number) => void;
  readonly onHoverEnd: () => void;
  readonly onClose: () => void;
}

/** One candidate of the power report. */
interface PowerReportRow {
  readonly node: TreeNodeView;
  readonly delta: number;
  readonly points: number;
  readonly perPoint: number;
  /** Change relative to the baseline. `undefined` without a positive baseline. */
  readonly relative: number | undefined;
}

const POWER_STAT_LABELS: Readonly<Record<PowerStat, string>> = {
  chaos_max_hit: "Chaos Max Hit",
  cold_max_hit: "Cold Max Hit",
  combined_dps: "Combined DPS",
  dps: "DPS",
  ehp: "EHP",
  es: "ES",
  fire_max_hit: "Fire Max Hit",
  full_dps: "Full DPS",
  life: "Life",
  lightning_max_hit: "Lightning Max Hit",
  physical_max_hit: "Physical Max Hit",
};

const SORT_LABELS: Readonly<Record<PowerReportSort, string>> = {
  per_point: "Delta / Pt",
  points: "Points",
  total: "Total Delta",
};

type Compare = (left: PowerReportRow, right: PowerReportRow) => number;

/** Best first: the highest score, or the fewest points. Ties fall to the next column. */
const COMPARE: Readonly<Record<PowerReportSort, Compare>> = {
  per_point: (left, right) => right.perPoint - left.perPoint || right.delta - left.delta,
  points: (left, right) => left.points - right.points || right.perPoint - left.perPoint,
  total: (left, right) => right.delta - left.delta || right.perPoint - left.perPoint,
};

/**
 * The change relative to `baseline`, or `undefined` when the baseline is not positive or the
 * ratio is not finite (a large delta on a subnormal baseline).
 */
function relativeGain(delta: number, baseline: number): number | undefined {
  const relative = delta / baseline;
  if (baseline > 0 && Number.isFinite(relative)) {
    return relative;
  }
  return undefined;
}

function reportRow(entry: NodePowerEntry, node: TreeNodeView, baseline: number): PowerReportRow {
  return {
    delta: entry.delta,
    node,
    perPoint: powerScore(entry, "per_point"),
    points: entry.points,
    relative: relativeGain(entry.delta, baseline),
  };
}

/** The candidates with a positive delta, best first by `sort`, then by node ID. */
function powerReportRows(
  result: NodePowerResult | undefined,
  nodeById: ReadonlyMap<number, TreeNodeView>,
  sort: PowerReportSort,
): readonly PowerReportRow[] {
  if (result === undefined) {
    return [];
  }
  const rows = result.entries.flatMap((entry) => {
    const node = nodeById.get(entry.node_id);
    if (node === undefined || !(entry.delta > 0)) {
      return [];
    }
    return [reportRow(entry, node, result.baseline_value)];
  });
  return rows.toSorted((left, right) => COMPARE[sort](left, right) || left.node.id - right.node.id);
}

/** The change in percent of the baseline, or a dash without a positive baseline. */
function formatGain(relative: number | undefined): string {
  if (relative === undefined) {
    return "—";
  }
  return formatRelativeDelta(relative);
}

export { POWER_STAT_LABELS, SORT_LABELS, formatGain, powerReportRows, relativeGain };
export { formatSignedDelta } from "../../tabs/skills/ranking/format-rank";
export type { PowerReportRow, PowerReportSort, PowerReportState };
