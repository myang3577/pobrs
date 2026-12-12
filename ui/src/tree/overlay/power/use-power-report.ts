// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

// Indexes, zero, one, and geometry or format values read clearer as literals.
/* oxlint-disable eslint/no-magic-numbers */

import type { NodePowerResult, TreeGraphView, TreeNodeView } from "../../../backend/types";
import { useCallback, useMemo, useState } from "react";
import type { NodePowerOptions } from "../../toolbar/power/use-node-power";
import type { PowerReportState } from "./power-report";
import { metricKey } from "../../toolbar/power/power-stats";
import { useNodePower } from "../../toolbar/power/use-node-power";

type NodePower = ReturnType<typeof useNodePower>;

const NO_ROW_PATH: readonly number[] | undefined = undefined;

interface PowerReportOptions {
  readonly tree: TreeGraphView;
  /** Allocated node IDs. An allocated node has no focus ring. */
  readonly allocated: ReadonlySet<number>;
  /** Changes when another build loads. A new build drops the focus and the hovered row. */
  readonly buildGeneration: number | undefined;
  /** The path to a node. `undefined` when no valid path exists. */
  readonly pathTo: (nodeId: number) => readonly number[] | undefined;
  readonly onCenter: (node: { readonly x: number; readonly y: number }) => void;
  /** The label of the measured stat. */
  readonly label: string;
}

interface PowerReport {
  /** The node that a report row click focused last. */
  readonly focusedId: number | undefined;
  readonly clearFocus: () => void;
  /** The path to the node of the hovered report row. `undefined` without one. */
  readonly previewPath: readonly number[] | undefined;
  /** The drawer state. `undefined` when the drawer is closed. */
  readonly panel: PowerReportState | undefined;
}

/** Whether `nodeId` is an unallocated row of the report: a node with a positive power. */
function isReportRow(result: NodePowerResult | undefined, nodeId: number): boolean {
  return (
    result?.entries.some(
      (entry) => entry.node_id === nodeId && !entry.allocated && entry.power > 0,
    ) ?? false
  );
}

/**
 * The path to the hovered row of an open drawer. `undefined` without one, when the row is not in
 * the current result, or when the path is empty, so the canvas hover preview stays in use.
 */
function rowPath(
  power: Pick<NodePower, "reportOpen" | "result">,
  hoverId: number | undefined,
  pathTo: PowerReportOptions["pathTo"],
): readonly number[] | undefined {
  if (!power.reportOpen || hoverId === undefined || !isReportRow(power.result, hoverId)) {
    return NO_ROW_PATH;
  }
  const path = pathTo(hoverId);
  if (path === undefined || path.length === 0) {
    return NO_ROW_PATH;
  }
  return path;
}

/** A focused report row and whether its node was allocated when the row was clicked. */
interface FocusRow {
  readonly nodeId: number;
  readonly allocated: boolean;
}

/** The focused node, or `undefined` when an edit allocated or removed it since the click. */
function activeFocusId(
  focus: FocusRow | undefined,
  allocated: ReadonlySet<number>,
): number | undefined {
  if (focus === undefined || allocated.has(focus.nodeId) !== focus.allocated) {
    return undefined;
  }
  return focus.nodeId;
}

interface HoverRow {
  readonly nodeId: number;
  readonly result: NodePowerResult;
}

function activeHoverId(
  hover: HoverRow | undefined,
  result: NodePowerResult | undefined,
): number | undefined {
  if (hover !== undefined && hover.result === result) {
    return hover.nodeId;
  }
  return undefined;
}

/** Hover state scoped to the active `NodePowerResult` identity so recalculations clear it. */
function useHoverRow(
  result: NodePowerResult | undefined,
  reset: boolean,
): {
  readonly hoverId: number | undefined;
  readonly setHoverId: (nodeId: number | undefined) => void;
} {
  const [hover, setHover] = useState<HoverRow>();
  if (hover !== undefined && (reset || hover.result !== result)) {
    setHover(undefined);
  }
  const setHoverId = useCallback(
    (nodeId: number | undefined) => {
      if (nodeId === undefined || result === undefined) {
        setHover(undefined);
        return;
      }
      setHover({ nodeId, result });
    },
    [result],
  );
  return { hoverId: activeHoverId(hover, result), setHoverId };
}

/** Focus state that clears on `reset` or when an edit allocates or removes the focused node. */
function useFocusRow(
  allocated: ReadonlySet<number>,
  reset: boolean,
): {
  readonly focusedId: number | undefined;
  readonly setFocusedId: (nodeId: number | undefined) => void;
} {
  const [focus, setFocus] = useState<FocusRow>();
  const focusedId = activeFocusId(focus, allocated);
  if (focus !== undefined && (reset || focusedId === undefined)) {
    // Clearing on scope change or an edit of the node prevents Undo from restoring an old ring.
    setFocus(undefined);
  }
  const setFocusedId = useCallback(
    (nodeId: number | undefined) => {
      if (nodeId === undefined) {
        setFocus(undefined);
        return;
      }
      setFocus({ allocated: allocated.has(nodeId), nodeId });
    },
    [allocated],
  );
  return { focusedId, setFocusedId };
}

/**
 * The focused node and the hovered row. Both clear when the build, the stat, or the drawer state
 * changes; the focus clears when an edit allocates or removes its node, and the hover clears when
 * the power result changes.
 */
function useReportSelection(
  power: Pick<NodePower, "metric" | "reportOpen" | "result">,
  allocated: ReadonlySet<number>,
  buildGeneration: number | undefined,
): {
  readonly focusedId: number | undefined;
  readonly setFocusedId: (nodeId: number | undefined) => void;
  readonly hoverId: number | undefined;
  readonly setHoverId: (nodeId: number | undefined) => void;
} {
  const scope = `${buildGeneration ?? "none"}:${metricKey(power.metric)}:${String(power.reportOpen)}`;
  const [selectionScope, setSelectionScope] = useState(scope);
  const reset = selectionScope !== scope;
  if (reset) {
    // React renders again before it paints, so a stale focus or hover never shows.
    setSelectionScope(scope);
  }
  return { ...useFocusRow(allocated, reset), ...useHoverRow(power.result, reset) };
}

/** The power report drawer, its focused node, and the path preview of its hovered row. */
function usePowerReport(power: NodePower, options: PowerReportOptions): PowerReport {
  const { tree, allocated, buildGeneration, pathTo, onCenter, label } = options;
  const { reportOpen, result, setReportOpen, shown, loading, error } = power;
  const { focusedId, hoverId, setFocusedId, setHoverId } = useReportSelection(
    power,
    allocated,
    buildGeneration,
  );
  const nodeById = useMemo(() => new Map(tree.nodes.map((node) => [node.id, node])), [tree]);
  const previewPath = useMemo(
    () => rowPath({ reportOpen, result }, hoverId, pathTo),
    [hoverId, pathTo, reportOpen, result],
  );
  const clearFocus = useCallback(() => {
    setFocusedId(undefined);
  }, [setFocusedId]);
  const panel = useMemo((): PowerReportState | undefined => {
    if (!reportOpen) {
      return undefined;
    }
    return {
      error,
      focusedId,
      label,
      loading,
      nodeById,
      onClose: () => {
        setReportOpen(false);
      },
      onHover: setHoverId,
      onHoverEnd: () => {
        setHoverId(undefined);
      },
      onSelect: (node: TreeNodeView) => {
        onCenter(node);
        setFocusedId(node.id);
      },
      result,
      shown,
    };
  }, [
    error,
    focusedId,
    label,
    loading,
    nodeById,
    onCenter,
    reportOpen,
    result,
    setFocusedId,
    setHoverId,
    setReportOpen,
    shown,
  ]);
  return { clearFocus, focusedId, panel, previewPath };
}

/** The power heatmap of the build and its report drawer. */
function usePowerWithReport(
  request: NodePowerOptions,
  options: Omit<PowerReportOptions, "label">,
): { readonly power: NodePower; readonly report: PowerReport } {
  const power = useNodePower(request);
  const report = usePowerReport(power, { ...options, label: power.label });
  return { power, report };
}

export { usePowerWithReport };
