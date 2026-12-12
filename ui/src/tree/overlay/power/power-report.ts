// Zero, one, and the signs of the sort orders read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type {
  NodePowerEntry,
  NodePowerResult,
  TreeNodeKind,
  TreeNodeView,
} from "../../../backend/types";

/** The rows that the report lists (`filterSelect`): unallocated or allocated nodes. */
type PowerReportFilter = "allocated" | "unallocated";

/** A sortable column of the report. */
type PowerReportColumn = "per_point" | "points" | "power" | "type";

/** How the report lists its rows. */
interface PowerReportView {
  readonly filter: PowerReportFilter;
  /** Whether mastery effects are rows ("Show Masteries"). */
  readonly showMasteries: boolean;
  /** The column of the last sort. `undefined` keeps the order of the result. */
  readonly sort: PowerReportColumn | undefined;
}

/** The power report drawer: its result and the actions of its rows. */
interface PowerReportState {
  /** The label of the measured stat. */
  readonly label: string;
  /** Whether the heatmap shows, so the result builds. */
  readonly shown: boolean;
  /** Whether the result of the current stat is calculating. */
  readonly loading: boolean;
  /** Message of the failed calculation. Empty when none failed. */
  readonly error: string;
  /** The result. `undefined` while it loads, after it failed, or when the heatmap is off. */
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

/** One row of the report: a node, or one effect of a mastery. */
interface PowerReportRow {
  readonly key: string;
  readonly node: TreeNodeView;
  /** The node type of upstream, such as `Notable`. */
  readonly type: string;
  readonly name: string;
  readonly entry: NodePowerEntry;
}

const TYPE_LABELS: Partial<Readonly<Record<TreeNodeKind, string>>> = {
  keystone: "Keystone",
  mastery: "Mastery",
  normal: "Normal",
  notable: "Notable",
};

/** The name of a row: a mastery shows its effect (`node.dn: effect lines`). */
function rowName(node: TreeNodeView, effect: number | null): string {
  const lines = node.mastery_effects.find((each) => each.id === effect)?.stats ?? [];
  if (lines.length === 0) {
    return node.name;
  }
  return `${node.name}: ${lines.join(" / ")}`;
}

/** The row of `entry`, or `undefined` when the report does not list its node. */
function reportRow(
  entry: NodePowerEntry,
  nodeById: ReadonlyMap<number, TreeNodeView>,
): PowerReportRow | undefined {
  const node = nodeById.get(entry.node_id);
  const type = TYPE_LABELS[node?.kind ?? "start"];
  if (node === undefined || type === undefined || node.ascendancy) {
    return undefined;
  }
  return {
    entry,
    key: `${node.id}:${entry.mastery_effect ?? ""}`,
    name: rowName(node, entry.mastery_effect),
    node,
    type,
  };
}

/** Whether `row` shows in `view` (`PowerReportListControl:ReList`). */
function isListed(row: PowerReportRow, view: PowerReportView): boolean {
  if (!view.showMasteries && row.type === "Mastery") {
    return false;
  }
  if (view.filter === "allocated") {
    return row.entry.allocated;
  }
  return !row.entry.allocated && row.entry.power > 0;
}

type Compare = (left: PowerReportRow, right: PowerReportRow) => number;

/** Upstream points: a node without a path (`Anoint`) sorts last. */
function pointsOrder(row: PowerReportRow): number {
  return row.entry.points ?? Number.POSITIVE_INFINITY;
}

/** `1` to sort the lowest first, or `-1` to sort the highest first. */
function direction(lowestFirst: boolean): number {
  if (lowestFirst) {
    return 1;
  }
  return -1;
}

/** The order of a column (`ReSort`). Allocated rows lose power, so the lowest comes first. */
function columnCompare(column: PowerReportColumn, allocated: boolean): Compare {
  const sign = direction(allocated);
  function byPower(left: PowerReportRow, right: PowerReportRow): number {
    return sign * (left.entry.power - right.entry.power);
  }
  switch (column) {
    case "type": {
      return (left, right) => left.type.localeCompare(right.type) || byPower(left, right);
    }
    case "points": {
      return (left, right) => pointsOrder(left) - pointsOrder(right) || byPower(left, right);
    }
    case "per_point": {
      return (left, right) =>
        sign * (left.entry.per_point - right.entry.per_point) ||
        pointsOrder(left) - pointsOrder(right);
    }
    case "power": {
      return byPower;
    }
    default: {
      return byPower;
    }
  }
}

/**
 * The rows of `view`. Without a sort, the rows keep the order of the report: the best power first
 * (`TreeTab:BuildPowerReportList`).
 */
function powerReportRows(
  result: NodePowerResult | undefined,
  nodeById: ReadonlyMap<number, TreeNodeView>,
  view: PowerReportView,
): readonly PowerReportRow[] {
  if (result === undefined) {
    return [];
  }
  const rows = result.entries.flatMap((entry) => {
    const row = reportRow(entry, nodeById);
    if (row === undefined || !isListed(row, view)) {
      return [];
    }
    return [row];
  });
  const sign = direction(result.lower_is_better);
  const ordered = rows.toSorted((left, right) => sign * (left.entry.power - right.entry.power));
  if (view.sort === undefined) {
    return ordered;
  }
  return ordered.toSorted(columnCompare(view.sort, view.filter === "allocated"));
}

/** Whether a value is an improvement, a loss, or neither, for the colour of its text. */
function powerTone(value: number, lowerIsBetter: boolean): "negative" | "neutral" | "positive" {
  // A decrease of a stat where lower is better is an improvement.
  const improvement = -direction(lowerIsBetter) * value;
  if (improvement > 0) {
    return "positive";
  }
  if (improvement < 0) {
    return "negative";
  }
  return "neutral";
}

/** The points of a row: `Anoint` when no path reaches its node. */
function pointsText(entry: NodePowerEntry): string {
  if (entry.points === null) {
    return "Anoint";
  }
  return String(entry.points);
}

export { pointsText, powerReportRows, powerTone };
export type {
  PowerReportColumn,
  PowerReportFilter,
  PowerReportRow,
  PowerReportState,
  PowerReportView,
};
