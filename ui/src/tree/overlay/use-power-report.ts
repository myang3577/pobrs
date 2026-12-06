// Props, DOM nodes, events, and canvas contexts are mutable types that the rule rejects.
/* oxlint-disable typescript/prefer-readonly-parameter-types */

import type { TreeGraphView, TreeNodeView } from "../../backend/types";
import { useCallback, useMemo, useState } from "react";
import type { NodePowerRequest } from "../toolbar/use-node-power";
import type { PowerReportState } from "./power-report";
import { useNodePower } from "../toolbar/use-node-power";

type NodePower = ReturnType<typeof useNodePower>;

const NO_ROW_PATH: readonly number[] | undefined = undefined;

interface PowerReportOptions {
  readonly tree: TreeGraphView;
  /** The path to a node. `undefined` when no valid path exists. */
  readonly pathTo: (nodeId: number) => readonly number[] | undefined;
  readonly onCenter: (node: { readonly x: number; readonly y: number }) => void;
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

/** The path to the hovered row of an open drawer. `undefined` without one. */
function rowPath(
  open: boolean,
  hoverId: number | undefined,
  pathTo: PowerReportOptions["pathTo"],
): readonly number[] | undefined {
  if (open && hoverId !== undefined) {
    return pathTo(hoverId);
  }
  return NO_ROW_PATH;
}

/** The power report drawer, its focused node, and the path preview of its hovered row. */
function usePowerReport(power: NodePower, options: PowerReportOptions): PowerReport {
  const { tree, pathTo, onCenter } = options;
  const { reportOpen, result, setReportOpen } = power;
  const [focusedId, setFocusedId] = useState<number>();
  const [hoverId, setHoverId] = useState<number>();
  const nodeById = useMemo(() => new Map(tree.nodes.map((node) => [node.id, node])), [tree]);
  const previewPath = useMemo(
    () => rowPath(reportOpen, hoverId, pathTo),
    [hoverId, pathTo, reportOpen],
  );
  const clearFocus = useCallback(() => {
    setFocusedId(undefined);
  }, []);
  const panel = useMemo((): PowerReportState | undefined => {
    if (!reportOpen) {
      return undefined;
    }
    return {
      focusedId,
      nodeById,
      onClose: () => {
        setHoverId(undefined);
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
    };
  }, [focusedId, nodeById, onCenter, reportOpen, result, setReportOpen]);
  return { clearFocus, focusedId, panel, previewPath };
}

/** The power heatmap of the build and its report drawer. */
function usePowerWithReport(
  request: NodePowerRequest,
  options: PowerReportOptions,
): { readonly power: NodePower; readonly report: PowerReport } {
  const power = useNodePower(request);
  const report = usePowerReport(power, options);
  return { power, report };
}

export { usePowerWithReport };
